//! Conversation mode: the call that picks a scene, and the turn where a teacher
//! plays it. A turn's reply is an envelope, so a correction never enters the
//! spoken line.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use ts_rs::TS;

use sapling_domain::types::{
    ConversationCorrection, ConversationDetail, ConversationExchange, ConversationLearnerTurn,
    ConversationLine, ConversationOutcome, ConversationScenario, ConversationTeacherTurn,
    KnowledgeItem, LearnerRole, Level, Speaker, TeacherRole,
};

use crate::client::{ChatRequest, Completion, ErrorKind, Llm, LlmError, Message, Transport};
use crate::json::{fenced, parse_reply, strict_schema};
use crate::reading::MAX_TOPIC_CHARS;
use crate::text::{same_romanization, template};
use crate::tools::{self, mock_call, word_lines, ToolName};
use crate::{
    level_for, needed, non_blank, trimmed, truncated, Learner, LearnerProfile, Outcome, Store,
};

const SCENARIO_PROMPT: &str = include_str!("../prompts/scenario.txt");
const TEACHER_PROMPT: &str = include_str!("../prompts/teacher.txt");
const WORDS_LEAD: &str = include_str!("../prompts/teacher-words.txt");
const NO_WORDS: &str = include_str!("../prompts/teacher-no-words.txt");
const MOCK: &str = include_str!("../fixtures/conversation.json");

/// Re-sent every turn, so a running cost; the newest words are kept.
pub const MAX_CONTEXT_WORDS: usize = 200;
/// One tool, no read-then-write: the second round is for answering.
pub const MAX_TOOL_ROUNDS: usize = 2;
const MAX_REPLY_TOKENS: u32 = 2000;
const MAX_SCENARIO_TOKENS: u32 = 2000;
/// When the model said nothing usable: a pause, never words put in its mouth.
pub const ROUND_LIMIT_REPLY: &str = "…";

#[derive(Debug, Clone, Default, Deserialize, TS)]
pub struct ScenarioArgs {
    /// Blank means "you choose".
    #[serde(default)]
    #[ts(optional)]
    pub topic: Option<String>,
}

#[derive(Debug, Clone, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TurnArgs {
    pub conversation_id: String,
    /// Exactly what the learner typed.
    pub text: String,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
struct Line {
    text: String,
    reading: Option<String>,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum FirstSpeaker {
    Teacher,
    Learner,
}

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct SceneReply {
    setting: String,
    teacher_role: String,
    learner_role: String,
    goal: Option<String>,
    complication: Option<String>,
    first_speaker: FirstSpeaker,
    opener: Option<Line>,
    opener_translation: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct CorrectionReply {
    corrected: Line,
    note: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum OutcomeReply {
    Achieved,
    Failed,
}

impl From<OutcomeReply> for ConversationOutcome {
    fn from(value: OutcomeReply) -> Self {
        match value {
            OutcomeReply::Achieved => ConversationOutcome::Achieved,
            OutcomeReply::Failed => ConversationOutcome::Failed,
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
struct TurnReply {
    reply: Line,
    translation: Option<String>,
    heard: Option<Line>,
    correction: Option<CorrectionReply>,
    outcome: Option<OutcomeReply>,
    outcome_note: Option<String>,
}

/// A line with its text, or none; a blank reading is no reading.
fn line(raw: Line) -> Option<ConversationLine> {
    let text = raw.text.trim();
    (!text.is_empty()).then(|| ConversationLine {
        text: text.to_owned(),
        reading: trimmed(raw.reading.as_deref()),
    })
}

pub fn scenario_request(learner: &Learner, topic: Option<&str>) -> ChatRequest {
    let profile = &learner.profile;
    let system = template(
        SCENARIO_PROMPT,
        &[
            ("level", level_for(learner.word_count).as_str()),
            ("target", &profile.target_language),
            ("native", &profile.native_language),
        ],
    );
    let user = match non_blank(topic) {
        Some(topic) => format!(
            "Topic the learner asked for: {}",
            truncated(topic, MAX_TOPIC_CHARS)
        ),
        None => "The learner did not name a topic. Choose one.".to_owned(),
    };
    ChatRequest {
        messages: vec![Message::System(system), Message::User(user)],
        schema: Some((
            "conversation_scenario".to_owned(),
            strict_schema::<SceneReply>(),
        )),
        temperature: Some(0.9),
        max_tokens: Some(MAX_SCENARIO_TOKENS),
        ..ChatRequest::default()
    }
}

/// Strict: there is no playing a scene without its roles. The one thing
/// normalized is the opener: teacher-first needs one, learner-first drops it.
pub fn parse_scenario(raw: &str) -> Result<ConversationScenario, LlmError> {
    let unusable = || {
        LlmError::new(
            ErrorKind::BadResponse,
            "The model returned a scene in an unexpected shape. Try again.",
        )
    };
    let reply: SceneReply = parse_reply(raw).ok_or_else(unusable)?;
    let setting = trimmed(Some(&reply.setting)).ok_or_else(unusable)?;
    let teacher_role = trimmed(Some(&reply.teacher_role)).ok_or_else(unusable)?;
    let learner_role = trimmed(Some(&reply.learner_role)).ok_or_else(unusable)?;
    let opener = match reply.first_speaker {
        FirstSpeaker::Teacher => reply.opener.and_then(line),
        FirstSpeaker::Learner => None,
    };
    Ok(ConversationScenario {
        setting,
        teacher_role,
        learner_role,
        goal: trimmed(reply.goal.as_deref()),
        complication: trimmed(reply.complication.as_deref()),
        first_speaker: if opener.is_some() {
            Speaker::Teacher
        } else {
            Speaker::Learner
        },
        opener_translation: opener
            .as_ref()
            .and(trimmed(reply.opener_translation.as_deref())),
        opener,
    })
}

fn mock_fixture() -> Value {
    serde_json::from_str(MOCK).expect("a fixture is JSON")
}

fn mock_scenario(topic: Option<&str>) -> String {
    let mut scene = mock_fixture()["scenario"].take();
    if let Some(topic) = non_blank(topic) {
        let setting = format!(
            "{} You asked to talk about: {topic}.",
            scene["setting"].as_str().unwrap_or_default()
        );
        scene["setting"] = json!(setting);
    }
    fenced(&scene)
}

/// Writes a scene, stores it and answers its conversation's id.
pub async fn start<T: Transport, S: Store>(
    llm: &Llm<T>,
    store: &S,
    args: &ScenarioArgs,
) -> Outcome<String> {
    let learner = crate::learner(store).await?;
    let topic = non_blank(args.topic.as_deref());
    let completion = llm
        .complete_or_mock(&scenario_request(&learner, topic), || mock_scenario(topic))
        .await?;
    let scene = parse_scenario(&completion.content)?;
    Ok(store.ask("addConversation", json!([scene, topic])).await?)
}

/// A hard shape rather than "at their level", and always a question at the
/// end: that is what hands the turn back.
fn reply_length(level: Level) -> &'static str {
    match level {
        Level::Beginner | Level::Elementary => {
            "one short sentence, then one short question. No more than that."
        }
        Level::Intermediate => "one or two short sentences, then one question.",
        Level::Advanced => "two or three sentences, then one question.",
    }
}

/// Newest first, `term (reading) = meaning`: paid for on every turn.
pub fn word_block(items: &[KnowledgeItem]) -> String {
    let mut recent: Vec<&KnowledgeItem> = items.iter().collect();
    recent.sort_by(|a, b| b.introduced_at.total_cmp(&a.introduced_at));
    recent
        .iter()
        .take(MAX_CONTEXT_WORDS)
        .map(|item| match &item.romanization {
            Some(reading) => format!("{} ({reading}) = {}", item.term, item.meaning),
            None => format!("{} = {}", item.term, item.meaning),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The scene is fixed for the session and the word list only grows, so the
/// list goes last and the prefix stays cacheable.
pub fn system_prompt(
    profile: &LearnerProfile,
    scenario: &ConversationScenario,
    items: &[KnowledgeItem],
) -> String {
    let target = profile.target_language.as_str();
    let level = level_for(items.len());
    let goal_block = match scenario.goal.as_deref() {
        Some(goal) => {
            let mut block = format!("\nThe learner's goal: {goal}");
            if let Some(complication) = scenario.complication.as_deref() {
                block.push_str(&format!(
                    "\nYour private brief (do not reveal it directly unless the learner earns it): {complication}"
                ));
            }
            block.push_str(&format!(
                "\nPlay the obstacle honestly: do not give in on the first turn, push back naturally in character, and stay fair — once the learner makes a reasonable case or solves the problem in {target}, let them succeed."
            ));
            block
        }
        None => String::new(),
    };
    let rules = template(
        TEACHER_PROMPT,
        &[
            ("level", level.as_str()),
            ("target", target),
            ("native", &profile.native_language),
            ("setting", &scenario.setting),
            ("teacher_role", &scenario.teacher_role),
            ("learner_role", &scenario.learner_role),
            ("goal_block", &goal_block),
            ("reply_length", reply_length(level)),
        ],
    );
    let block = word_block(items);
    let words = if block.is_empty() {
        template(NO_WORDS, &[("target", target)])
    } else {
        format!("{}\n{block}", template(WORDS_LEAD, &[("target", target)]))
    };
    format!("{rules}\n\n{words}")
}

fn replay(line: &ConversationLine) -> Value {
    json!({ "text": line.text, "reading": line.reading })
}

/// The teacher's lines go back as the whole envelope they came from: a bare
/// line would teach the model the wrong contract.
fn history_messages(history: &[ConversationExchange]) -> Vec<Message> {
    let mut messages = Vec::new();
    for ConversationExchange {
        learner, teacher, ..
    } in history
    {
        let learner = learner.as_ref();
        messages.extend(learner.map(|learner| Message::User(learner.text.clone())));
        let envelope = json!({
            "reply": replay(&teacher.reply),
            "translation": teacher.translation,
            "heard": learner.and_then(|l| l.heard.as_ref()).map(replay),
            "correction": learner.and_then(|l| l.correction.as_ref()).map(|c| json!({
                "corrected": replay(&c.corrected),
                "note": c.note,
            })),
            "outcome": teacher.outcome,
            "outcomeNote": teacher.outcome_note,
        });
        messages.push(Message::assistant(envelope.to_string()));
    }
    messages
}

struct Parsed {
    reply: ConversationLine,
    translation: Option<String>,
    heard: Option<ConversationLine>,
    correction: Option<ConversationCorrection>,
    outcome: Option<ConversationOutcome>,
    outcome_note: Option<String>,
}

/// A reply that will not parse is prose, and prose is the line; a broken
/// envelope is never shown, so it becomes a pause.
fn parse_turn(raw: &str) -> Parsed {
    let envelope = parse_reply::<TurnReply>(raw).and_then(|reply| {
        let outcome = reply.outcome.map(ConversationOutcome::from);
        let outcome_note = outcome
            .as_ref()
            .and_then(|_| trimmed(reply.outcome_note.as_deref()));
        Some(Parsed {
            reply: line(reply.reply)?,
            translation: trimmed(reply.translation.as_deref()),
            heard: reply.heard.and_then(line),
            correction: reply.correction.and_then(|c| {
                Some(ConversationCorrection {
                    corrected: line(c.corrected)?,
                    note: trimmed(c.note.as_deref()),
                })
            }),
            outcome,
            outcome_note,
        })
    });
    envelope.unwrap_or_else(|| {
        let text = raw.trim();
        let looks_like_json = text.starts_with('{') || text.starts_with("```");
        Parsed {
            reply: ConversationLine {
                text: if looks_like_json || text.is_empty() {
                    ROUND_LIMIT_REPLY.to_owned()
                } else {
                    text.to_owned()
                },
                reading: None,
            },
            translation: None,
            heard: None,
            correction: None,
            outcome: None,
            outcome_note: None,
        }
    })
}

/// A correction that matches what was typed corrected nothing: the script
/// exactly, the reading loosely (a learner cannot type tone marks).
fn is_no_op(typed: &str, corrected: &ConversationLine) -> bool {
    let typed = typed.trim();
    typed == corrected.text
        || corrected
            .reading
            .as_deref()
            .is_some_and(|reading| same_romanization(typed, reading))
}

/// Plays one exchange, stores it after the latest one and answers it. A failed
/// turn stores nothing.
pub async fn send<T: Transport, S: Store>(
    llm: &Llm<T>,
    store: &S,
    args: &TurnArgs,
) -> Outcome<ConversationExchange> {
    let learner = crate::learner(store).await?;
    let items: Vec<KnowledgeItem> = store.ask("getAllItems", json!([])).await?;
    let detail: ConversationDetail = needed(
        store
            .ask("getConversation", json!([args.conversation_id]))
            .await?,
        "That conversation was deleted.",
    )?;
    let scenario = &detail.conversation.scenario;
    let mut messages = vec![Message::System(system_prompt(
        &learner.profile,
        scenario,
        &items,
    ))];
    messages.extend(history_messages(&detail.exchanges));
    messages.push(Message::User(args.text.clone()));

    let request = ChatRequest {
        messages,
        schema: Some(("teacher_turn".to_owned(), strict_schema::<TurnReply>())),
        temperature: Some(0.8),
        max_tokens: Some(MAX_REPLY_TOKENS),
        ..ChatRequest::default()
    };
    let ran = tools::run(
        llm,
        store,
        request,
        &[ToolName::AddWords],
        MAX_TOOL_ROUNDS,
        true,
        |messages| mock_turn(&detail, &args.text, messages),
    )
    .await?;

    let parsed = parse_turn(ran.said.as_deref().unwrap_or(ROUND_LIMIT_REPLY));
    // A surviving correction already carries the sentence in the script; a
    // no-op one still does, as what was heard.
    let (correction, unneeded) = match parsed.correction {
        Some(c) if is_no_op(&args.text, &c.corrected) => (None, Some(c.corrected)),
        other => (other, None),
    };
    let heard = match correction {
        Some(_) => None,
        None => parsed
            .heard
            .or(unneeded)
            .filter(|line| line.text != args.text.trim()),
    };
    // Only scenes with a goal can resolve with an outcome.
    let (outcome, outcome_note) = if scenario.goal.is_some() {
        (parsed.outcome, parsed.outcome_note)
    } else {
        (None, None)
    };
    let learner = ConversationLearnerTurn {
        role: LearnerRole::Learner,
        text: args.text.clone(),
        heard,
        correction,
    };
    let teacher = ConversationTeacherTurn {
        role: TeacherRole::Teacher,
        reply: parsed.reply,
        translation: parsed.translation,
        actions: ran.actions,
        outcome,
        outcome_note,
    };
    let exchange = json!([args.conversation_id, learner, teacher]);
    Ok(store.ask("addExchange", exchange).await?)
}

/// Capitalized and full-stopped: a rewrite that reliably differs from what
/// was typed, so the mock can exercise the correction and `heard` paths.
fn tidied(text: &str) -> Option<String> {
    let typed = text.trim();
    let mut chars = typed.chars();
    let first = chars.next()?;
    let mut out: String = first.to_uppercase().chain(chars).collect();
    if !out.ends_with(['.', '!', '?']) {
        out.push('.');
    }
    (out != typed).then_some(out)
}

/// Offline, the mock plays the teacher: `term = meaning` lines become an
/// `add_words` call, then a canned reply by turn number.
fn mock_turn(detail: &ConversationDetail, text: &str, messages: &[Message]) -> Completion {
    if let [.., Message::User(said)] = messages {
        let words = word_lines(said);
        if !words.is_empty() {
            return mock_call(ToolName::AddWords, json!({ "words": words }));
        }
    }
    let fixture = mock_fixture();
    let spoken = detail
        .exchanges
        .iter()
        .filter(|exchange| exchange.learner.is_some())
        .count();
    let replies = fixture["replies"].as_array().expect("mock replies");
    let reply = &replies[spoken % replies.len()];
    let rewrite = tidied(text).map(|text| json!({ "text": text, "reading": null }));
    let resolved = spoken == 3 && detail.conversation.scenario.goal.is_some();
    let envelope = json!({
        "reply": { "text": reply["text"], "reading": null },
        "translation": reply["translation"],
        "heard": if spoken == 2 { rewrite.clone() } else { None },
        "correction": match (spoken, rewrite) {
            (1, Some(corrected)) => Some(json!({ "corrected": corrected, "note": fixture["note"] })),
            _ => None,
        },
        "outcome": if resolved { Some("achieved") } else { None },
        "outcomeNote": if resolved { Some(&fixture["outcomeNote"]) } else { None },
    });
    fenced(&envelope).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::fake::{live, ok, Fake};
    use crate::client::HttpResponse;
    use crate::testing::TestStore;
    use pollster::block_on;
    use sapling_domain::types::{ConversationAction, ItemKind};

    fn profile() -> LearnerProfile {
        LearnerProfile {
            native_language: "English".into(),
            target_language: "Mandarin".into(),
            about: None,
        }
    }

    fn learner_of(word_count: usize) -> Learner {
        Learner {
            profile: profile(),
            word_count,
        }
    }

    fn item(id: &str, term: &str, romanization: Option<&str>) -> KnowledgeItem {
        KnowledgeItem {
            id: id.into(),
            kind: ItemKind::Vocab,
            term: term.into(),
            meaning: format!("meaning of {term}"),
            romanization: romanization.map(str::to_owned),
            notes: None,
            introduced_at: 1.0,
            cards: None,
        }
    }

    /// A word list of `n` distinct words.
    fn library(n: usize) -> Vec<KnowledgeItem> {
        (0..n)
            .map(|i| item(&format!("w{i}"), &format!("词{i}"), None))
            .collect()
    }

    fn scene() -> ConversationScenario {
        ConversationScenario {
            setting: "A tea house.".into(),
            teacher_role: "the waiter".into(),
            learner_role: "a guest".into(),
            goal: None,
            complication: None,
            first_speaker: Speaker::Teacher,
            opener: None,
            opener_translation: None,
        }
    }

    /// A stored conversation playing `scene`, and what was said in it.
    struct Stage {
        store: TestStore,
        id: String,
    }

    impl Stage {
        fn new(scene: &ConversationScenario) -> Stage {
            let store = TestStore::new("Mandarin");
            let id = store.core("addConversation", json!([scene]));
            Stage {
                id: id.as_str().unwrap().to_owned(),
                store,
            }
        }

        fn said(&self, learner: Value, teacher: &str) {
            let teacher = json!({
                "role": "teacher", "reply": { "text": teacher }, "translation": "t", "actions": []
            });
            self.store
                .core("addExchange", json!([self.id, learner, teacher]));
        }

        fn send(&self, llm: &Llm<&Fake>, text: &str) -> ConversationExchange {
            let args = TurnArgs {
                conversation_id: self.id.clone(),
                text: text.into(),
            };
            block_on(send(llm, &self.store, &args)).unwrap()
        }

        fn stored(&self) -> Vec<Value> {
            let detail = self.store.core("getConversation", json!([self.id]));
            serde_json::from_value(detail["exchanges"].clone()).unwrap()
        }
    }

    fn reply(content: Value) -> Result<HttpResponse, String> {
        Ok(ok(
            json!({ "choices": [{ "message": { "content": content.to_string() } }] }),
        ))
    }

    fn envelope(heard: Value, correction: Value) -> Value {
        json!({
            "reply": { "text": "你要什么?", "reading": "nǐ yào shénme?" },
            "translation": "What do you want?",
            "heard": heard,
            "correction": correction,
            "outcome": null,
            "outcomeNote": null,
        })
    }

    /// One turn in a fresh conversation: the learner's half, and the teacher's.
    fn run(fake: &Fake, text: &str) -> (ConversationLearnerTurn, ConversationTeacherTurn) {
        let exchange = Stage::new(&scene()).send(&live(fake), text);
        (exchange.learner.unwrap(), exchange.teacher)
    }

    #[test]
    fn a_scene_is_parsed_strictly_and_its_opener_agrees_with_who_starts() {
        let scene = parse_scenario(
            &json!({
                "setting": " A market. ", "teacherRole": "a seller", "learnerRole": "a buyer",
                "goal": " Talk the price down. ", "complication": " Seller starts high. ",
                "firstSpeaker": "teacher", "opener": { "text": "你好!", "reading": " nǐ hǎo! " },
                "openerTranslation": "Hello!",
            })
            .to_string(),
        )
        .unwrap();
        assert_eq!(scene.setting, "A market.");
        assert_eq!(scene.goal.as_deref(), Some("Talk the price down."));
        assert_eq!(scene.complication.as_deref(), Some("Seller starts high."));
        assert_eq!(scene.first_speaker, Speaker::Teacher);
        assert_eq!(scene.opener.unwrap().reading.as_deref(), Some("nǐ hǎo!"));

        let no_opener = parse_scenario(
            &json!({
                "setting": "s", "teacherRole": "a", "learnerRole": "b",
                "goal": null, "complication": " ",
                "firstSpeaker": "teacher", "opener": null, "openerTranslation": "Hello!",
            })
            .to_string(),
        )
        .unwrap();
        assert_eq!(no_opener.first_speaker, Speaker::Learner);
        assert_eq!(no_opener.goal, None);
        assert_eq!(no_opener.complication, None);
        assert_eq!(no_opener.opener_translation, None);

        for broken in [
            "not json",
            r#"{"setting":"s"}"#,
            r#"{"setting":" ","teacherRole":"a","learnerRole":"b","firstSpeaker":"learner"}"#,
        ] {
            assert_eq!(
                parse_scenario(broken).unwrap_err().kind,
                ErrorKind::BadResponse
            );
        }
    }

    #[test]
    fn the_scenario_request_is_strict_and_carries_the_topic() {
        let request = scenario_request(
            &learner_of(crate::ELEMENTARY_WORDS),
            Some(&format!(" {} ", "x".repeat(200))),
        );
        let (name, schema) = request.schema.unwrap();
        assert_eq!(name, "conversation_scenario");
        assert_eq!(schema["required"].as_array().unwrap().len(), 8);
        assert_eq!(
            schema["properties"]["firstSpeaker"],
            json!({ "type": "string", "enum": ["teacher", "learner"] })
        );
        match &request.messages[..] {
            [Message::System(system), Message::User(user)] => {
                assert!(system.starts_with(
                    "You set up goal-driven role-play scenes for a elementary learner of Mandarin"
                ));
                assert_eq!(
                    user.chars().count(),
                    "Topic the learner asked for: ".len() + MAX_TOPIC_CHARS
                );
            }
            other => panic!("{other:?}"),
        }
        let fresh = scenario_request(&learner_of(0), None);
        assert!(matches!(&fresh.messages[0], Message::System(system)
            if system.starts_with("You set up goal-driven role-play scenes for a beginner learner")));
    }

    #[test]
    fn a_started_scene_is_stored_with_its_topic_and_opener() {
        let store = TestStore::new("Spanish");
        let args = ScenarioArgs {
            topic: Some(" football ".into()),
        };
        let id = block_on(start(&Llm::new(&Fake::default(), None), &store, &args)).unwrap();
        let stored = store.core("getConversation", json!([id]));
        let conversation = &stored["conversation"];
        assert_eq!(conversation["topic"], "football");
        assert!(conversation["scenario"]["setting"]
            .as_str()
            .unwrap()
            .ends_with("You asked to talk about: football."));
        let opener = &stored["exchanges"][0];
        assert_eq!(opener["teacher"]["reply"]["text"], "¡Hola! ¿Qué te pongo?");
        assert_eq!(
            opener["teacher"]["translation"],
            "Hello! What can I get you?"
        );
        assert!(opener.get("learner").is_none());
    }

    #[test]
    fn the_prompt_puts_the_scene_first_and_the_newest_words_last() {
        let mut old = item("a", "茶", Some("chá"));
        old.introduced_at = 1.0;
        let mut new = item("b", "水", None);
        new.introduced_at = 2.0;
        let prompt = system_prompt(&profile(), &scene(), &[old, new]);
        assert!(
            prompt.contains("The scene: A tea house. You are the waiter. The learner is a guest.")
        );
        assert!(prompt.contains("one short sentence, then one short question."));
        assert!(prompt.ends_with("\n水 = meaning of 水\n茶 (chá) = meaning of 茶"));
        assert!(!prompt.contains("{target}") && !prompt.contains("{reply_length}"));
        let empty = system_prompt(&profile(), &scene(), &[]);
        assert!(empty.ends_with("use only the most common words of Mandarin."));
    }

    #[test]
    fn the_teacher_is_pitched_at_the_level_the_word_list_reads_as() {
        let at = |n: usize| system_prompt(&profile(), &scene(), &library(n));
        let beginner = at(crate::ELEMENTARY_WORDS - 1);
        assert!(beginner.starts_with("You are role-playing a conversation with a beginner learner"));
        let intermediate = at(crate::INTERMEDIATE_WORDS);
        assert!(intermediate.contains("with a intermediate learner"));
        assert!(intermediate.contains("one or two short sentences, then one question."));
        let advanced = at(crate::ADVANCED_WORDS);
        assert!(advanced.contains("with a advanced learner"));
        assert!(advanced.contains("two or three sentences, then one question."));
    }

    #[test]
    fn history_replays_as_dialogue_with_each_envelope_paired_to_its_message() {
        let mut opened = scene();
        opened.opener = Some(ConversationLine {
            text: "你好".into(),
            reading: None,
        });
        opened.opener_translation = Some("t".into());
        let stage = Stage::new(&opened);
        let corrected = json!({
            "role": "learner", "text": "wo yao cha",
            "correction": { "corrected": { "text": "我要茶。", "reading": "wǒ yào chá." } }
        });
        stage.said(corrected, "好的");
        let fake = Fake::new(vec![reply(envelope(Value::Null, Value::Null))]);
        assert_eq!(stage.send(&live(&fake), "xie xie").index, 2.0);
        let messages = fake.body(0)["messages"].clone();
        let first: Value = serde_json::from_str(messages[1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(
            first,
            json!({ "reply": { "text": "你好", "reading": null }, "translation": "t", "heard": null, "correction": null, "outcome": null, "outcomeNote": null })
        );
        assert_eq!(
            messages[2],
            json!({ "role": "user", "content": "wo yao cha" })
        );
        let second: Value = serde_json::from_str(messages[3]["content"].as_str().unwrap()).unwrap();
        assert_eq!(
            second["correction"],
            json!({ "corrected": { "text": "我要茶。", "reading": "wǒ yào chá." }, "note": null })
        );
        assert_eq!(messages[4], json!({ "role": "user", "content": "xie xie" }));
    }

    #[test]
    fn a_correction_that_corrected_nothing_becomes_what_was_heard() {
        let line = json!({ "text": "你好吗?", "reading": "Nǐ hǎo ma?" });
        let fake = Fake::new(vec![reply(envelope(
            Value::Null,
            json!({ "corrected": line, "note": "tones" }),
        ))]);
        let (learner, teacher) = run(&fake, "ni hao ma?");
        assert_eq!(learner.correction, None);
        assert_eq!(learner.heard.unwrap().text, "你好吗?");
        assert_eq!(teacher.translation.as_deref(), Some("What do you want?"));
        assert_eq!(teacher.reply.reading.as_deref(), Some("nǐ yào shénme?"));
    }

    #[test]
    fn a_real_correction_leaves_no_heard_line() {
        let fake = Fake::new(vec![reply(envelope(
            json!({ "text": "我要茶。", "reading": "wǒ yào chá." }),
            json!({ "corrected": { "text": "我要茶。", "reading": "wǒ yào chá." }, "note": " " }),
        ))]);
        let (learner, _) = run(&fake, "wo yao cai");
        assert_eq!(learner.heard, None);
        let correction = learner.correction.unwrap();
        assert_eq!(correction.corrected.text, "我要茶。");
        assert_eq!(correction.note, None);
    }

    #[test]
    fn heard_is_dropped_when_it_is_what_they_typed() {
        let fake = Fake::new(vec![reply(envelope(
            json!({ "text": "你好", "reading": null }),
            Value::Null,
        ))]);
        assert_eq!(run(&fake, "你好").0.heard, None);
    }

    #[test]
    fn an_unparseable_reply_is_prose_or_a_pause() {
        let fake = Fake::new(vec![Ok(ok(
            json!({ "choices": [{ "message": { "content": "你好!" } }] }),
        ))]);
        assert_eq!(run(&fake, "hi").1.reply.text, "你好!");
        let fake = Fake::new(vec![reply(json!({ "reply": "a bare string" }))]);
        let (_, teacher) = run(&fake, "hi");
        assert_eq!(teacher.reply.text, ROUND_LIMIT_REPLY);
        assert_eq!(teacher.translation, None);
    }

    #[test]
    fn the_last_round_offers_no_tools() {
        let fake = Fake::new(vec![
            Ok(ok(
                json!({ "choices": [{ "message": { "content": "", "tool_calls": [
                { "id": "c", "function": { "name": "add_words", "arguments": "{\"words\":[{\"term\":\"茶\",\"meaning\":\"tea\",\"romanization\":\"chá\"}]}" } },
            ] } }] }),
            )),
            reply(envelope(Value::Null, Value::Null)),
        ]);
        let stage = Stage::new(&scene());
        let result = stage.send(&live(&fake), "cha");
        assert_eq!(fake.body(0)["tools"].as_array().unwrap().len(), 1);
        assert_eq!(
            fake.body(0)["response_format"]["json_schema"]["name"],
            "teacher_turn"
        );
        assert_eq!(
            fake.body(0)["response_format"]["json_schema"]["schema"]["properties"]["outcome"],
            json!({
                "anyOf": [
                    { "type": "string", "enum": ["achieved", "failed"] },
                    { "type": "null" }
                ]
            })
        );
        assert!(fake.body(1).get("tools").is_none());
        assert_eq!(
            result.teacher.actions,
            [ConversationAction {
                tool: "add_words".into(),
                summary: "Added 1 word: 茶".into(),
                ok: true
            }]
        );
        assert_eq!(stage.store.items()[0]["romanization"], "chá");
    }

    #[test]
    fn the_mock_files_words_walks_the_correction_and_heard_paths_and_resolves() {
        let fake = Fake::default();
        let llm = Llm::new(&fake, None);
        let mut goal = scene();
        goal.goal = Some("Order an ice cream.".into());
        let stage = Stage::new(&goal);

        let first = stage.send(&llm, "helado = ice cream");
        assert_eq!(first.teacher.reply.text, "Muy bien. ¿Algo más?");
        assert_eq!(first.teacher.actions[0].tool, "add_words");
        assert_eq!(stage.store.terms(), ["helado"]);
        let said = first.learner.unwrap();
        assert_eq!((said.heard, said.correction), (None, None));

        let second = stage.send(&llm, "un helado").learner.unwrap();
        assert_eq!(second.correction.unwrap().corrected.text, "Un helado.");
        assert_eq!(second.heard, None);

        let third = stage.send(&llm, "agua");
        let said = third.learner.unwrap();
        assert_eq!(said.heard.unwrap().text, "Agua.");
        assert_eq!(said.correction, None);
        assert_eq!(third.teacher.outcome, None);

        let last = stage.send(&llm, "¿algo secreto?");
        assert_eq!(last.teacher.outcome, Some(ConversationOutcome::Achieved));
        assert_eq!(stage.stored().last().unwrap(), &json!(last));
        assert!(fake.requests.borrow().is_empty());
    }

    #[test]
    fn a_failed_turn_stores_nothing_and_a_deleted_scene_is_said_so() {
        let stage = Stage::new(&scene());
        let args = TurnArgs {
            conversation_id: stage.id.clone(),
            text: "hola".into(),
        };
        let fake = Fake::new(vec![Err("offline".into())]);
        assert!(block_on(send(&live(&fake), &stage.store, &args)).is_err());
        assert!(stage.stored().is_empty());
        stage.store.core("deleteConversation", json!([stage.id]));
        let error = block_on(send(&live(&fake), &stage.store, &args)).unwrap_err();
        assert_eq!(error.message(), "That conversation was deleted.");
    }

    #[test]
    fn goal_driven_scenes_inject_brief_and_resolve_with_outcome() {
        let mut goal_scene = scene();
        goal_scene.goal = Some("Get a full refund.".into());
        goal_scene.complication = Some("Refuse until they show a receipt.".into());

        let prompt = system_prompt(&profile(), &goal_scene, &[]);
        assert!(prompt.contains("The learner's goal: Get a full refund."));
        assert!(prompt.contains("Refuse until they show a receipt."));

        let resolved_reply = json!({
            "reply": { "text": "好吧，给你退款。", "reading": "hǎo ba, gěi nǐ tuìkuǎn." },
            "translation": "Fine, here is your refund.",
            "heard": null,
            "correction": null,
            "outcome": "achieved",
            "outcomeNote": "You got the full refund."
        });
        let fake = Fake::new(vec![reply(resolved_reply.clone())]);
        let result = Stage::new(&goal_scene).send(&live(&fake), "我有发票");
        assert_eq!(result.teacher.outcome, Some(ConversationOutcome::Achieved));
        assert_eq!(
            result.teacher.outcome_note.as_deref(),
            Some("You got the full refund.")
        );

        // A scene without a goal drops any spurious outcome from the model.
        let fake_no_goal = Fake::new(vec![reply(resolved_reply)]);
        let (_, no_goal) = run(&fake_no_goal, "我有发票");
        assert_eq!(no_goal.outcome, None);
        assert_eq!(no_goal.outcome_note, None);
    }
}
