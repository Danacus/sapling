//! The three reading calls: a text written from the learner's vocabulary, one
//! word explained in its sentence, one line translated. Only a written text is
//! stored, and it carries no readings, translations or glossary.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use ts_rs::TS;

use sapling_challenges::brief::{Learner, ReadingStyle, TextBrief};
use sapling_domain::types::{Level, Segment};

use crate::client::{
    ChatRequest, ErrorKind, Llm, LlmError, Message, ProgressStepId, Result, Transport,
};
use crate::json::{fenced, fill, parse_reply, strict_schema};
use crate::{
    is_mandarin, level_for, needed, non_blank, truncated, LearnerProfile, Outcome, Store,
    MAX_ABOUT_CHARS, NO_PROFILE,
};

pub const MAX_VOCABULARY_TERMS: usize = 400;
pub const MAX_TOPIC_CHARS: usize = 120;

const GENERATE_PROMPT: &str = include_str!("../prompts/reading-generate.txt");
const LOOKUP_PROMPT: &str = include_str!("../prompts/reading-lookup.txt");
const TRANSLATE_PROMPT: &str = include_str!("../prompts/reading-translate.txt");

const TEXT_ES: &str = include_str!("../fixtures/reading-text-es.json");
const TEXT_ZH: &str = include_str!("../fixtures/reading-text-zh.json");
const LOOKUP_FIXTURE: &str = include_str!("../fixtures/reading-lookup.json");
const TRANSLATE_FIXTURE: &str = include_str!("../fixtures/reading-translate.json");

#[derive(Debug, Clone, Default, Deserialize, TS)]
pub struct WriteTextArgs {
    #[serde(default)]
    #[ts(optional)]
    pub topic: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub style: Option<ReadingStyle>,
}

/// A text that is in the library now.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct WrittenText {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Deserialize, TS)]
pub struct LookupWordArgs {
    /// Exactly as the text spells it.
    pub term: String,
    /// The sentence it stands in, which picks the sense.
    pub sentence: String,
    #[serde(default)]
    #[ts(optional)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, Deserialize, TS)]
pub struct TranslateLineArgs {
    /// One segment, verbatim.
    pub text: String,
    #[serde(default)]
    #[ts(optional)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReadingTextDraft {
    pub title: String,
    /// One untimed segment per paragraph.
    pub segments: Vec<Segment>,
}

/// One word explained. Never stored.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct GlossEntry {
    /// Exactly as the text spells it: the reader matches on it.
    pub term: String,
    /// Latin reading; absent for Latin-script targets.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reading: Option<String>,
    /// The short gloss a card would file, in the native language.
    pub meaning: String,
    /// The word's sense, nuance or grammar in this sentence. Display-only.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub explanation: Option<String>,
}

#[derive(Deserialize, Serialize, JsonSchema)]
struct TextReply {
    title: String,
    paragraphs: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
#[allow(dead_code)]
struct LookupReply {
    term: String,
    reading: Option<String>,
    meaning: String,
    explanation: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
struct TranslateReply {
    translation: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GeneratePayload<'a> {
    native: &'a str,
    target: &'a str,
    level: Level,
    #[serde(skip_serializing_if = "Option::is_none")]
    style: Option<ReadingStyle>,
    sentence_count: u32,
    // Before `about`: the topic outranks it, and earlier keys weigh more.
    #[serde(skip_serializing_if = "Option::is_none")]
    topic: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    about: Option<String>,
    focus: Vec<Value>,
    vocabulary: Vec<&'a str>,
}

#[derive(Serialize)]
struct LookupPayload<'a> {
    native: &'a str,
    target: &'a str,
    level: Level,
    term: &'a str,
    sentence: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<&'a str>,
}

#[derive(Serialize)]
struct TranslatePayload<'a> {
    native: &'a str,
    target: &'a str,
    text: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<&'a str>,
}

/// Sentences, not words: sentence length already grows with the level.
pub fn sentence_count(level: Level) -> u32 {
    match level {
        Level::Beginner => 6,
        Level::Elementary => 8,
        Level::Intermediate => 10,
        Level::Advanced => 12,
    }
}

/// Tighter sentence target for a 1–2 paragraph micro-story.
pub fn micro_story_sentence_count(level: Level) -> u32 {
    match level {
        Level::Beginner => 5,
        Level::Elementary => 6,
        Level::Intermediate => 7,
        Level::Advanced => 8,
    }
}

/// Trimmed, blanks dropped, deduplicated case-insensitively, capped — in order.
fn capped_terms(terms: &[String], limit: usize) -> Vec<&str> {
    let mut seen = std::collections::HashSet::new();
    terms
        .iter()
        .map(|term| term.trim())
        .filter(|term| !term.is_empty() && seen.insert(term.to_lowercase()))
        .take(limit)
        .collect()
}

fn request(system: &str, payload: &impl Serialize, schema: (&str, Value)) -> ChatRequest {
    ChatRequest {
        messages: vec![
            Message::System(system.trim_end().to_owned()),
            Message::User(serde_json::to_string(payload).expect("a payload serializes")),
        ],
        schema: Some((schema.0.to_owned(), schema.1)),
        ..ChatRequest::default()
    }
}

pub fn generate_request(
    brief: &TextBrief,
    topic: Option<&str>,
    style: ReadingStyle,
) -> ChatRequest {
    let profile = &brief.learner.profile;
    let level = level_for(brief.learner.word_count);
    let sentences = match style {
        ReadingStyle::MicroStory => micro_story_sentence_count(level),
        ReadingStyle::Standard => sentence_count(level),
    };
    let payload = GeneratePayload {
        native: &profile.native_language,
        target: &profile.target_language,
        level,
        style: (style != ReadingStyle::Standard).then_some(style),
        sentence_count: sentences,
        topic: non_blank(topic).map(|topic| truncated(topic, MAX_TOPIC_CHARS)),
        about: non_blank(profile.about.as_deref()).map(|about| truncated(about, MAX_ABOUT_CHARS)),
        focus: brief
            .focus
            .iter()
            .map(|word| json!({ "t": word.term, "m": word.meaning }))
            .collect(),
        vocabulary: capped_terms(&brief.vocabulary, MAX_VOCABULARY_TERMS),
    };
    ChatRequest {
        temperature: Some(0.9),
        ..request(
            GENERATE_PROMPT,
            &payload,
            ("reading_text", strict_schema::<TextReply>()),
        )
    }
}

pub fn lookup_request(learner: &Learner, args: &LookupWordArgs) -> ChatRequest {
    let profile = &learner.profile;
    let payload = LookupPayload {
        native: &profile.native_language,
        target: &profile.target_language,
        level: level_for(learner.word_count),
        term: args.term.trim(),
        sentence: args.sentence.trim(),
        title: non_blank(args.title.as_deref()),
    };
    ChatRequest {
        temperature: Some(0.3),
        ..request(
            LOOKUP_PROMPT,
            &payload,
            ("reading_lookup", strict_schema::<LookupReply>()),
        )
    }
}

pub fn translate_request(profile: &LearnerProfile, args: &TranslateLineArgs) -> ChatRequest {
    let payload = TranslatePayload {
        native: &profile.native_language,
        target: &profile.target_language,
        text: args.text.trim(),
        title: non_blank(args.title.as_deref()),
    };
    ChatRequest {
        temperature: Some(0.3),
        ..request(
            TRANSLATE_PROMPT,
            &payload,
            ("reading_translation", strict_schema::<TranslateReply>()),
        )
    }
}

fn bad(message: &str) -> LlmError {
    LlmError::new(ErrorKind::BadResponse, message)
}

/// Blank paragraphs are dropped; a text with none left is an error.
pub fn parse_text(raw: &str) -> Result<ReadingTextDraft> {
    let reply: TextReply = parse_reply(raw)
        .ok_or_else(|| bad("The model returned a text in an unexpected shape. Try again."))?;
    let segments: Vec<Segment> = reply
        .paragraphs
        .iter()
        .map(|paragraph| paragraph.trim())
        .filter(|paragraph| !paragraph.is_empty())
        .map(|text| Segment {
            text: text.to_owned(),
            start: None,
            end: None,
        })
        .collect();
    let title = reply.title.trim();
    if title.is_empty() || segments.is_empty() {
        return Err(bad("The model returned an empty text. Try again."));
    }
    Ok(ReadingTextDraft {
        title: title.to_owned(),
        segments,
    })
}

/// `term` comes from the request, not the reply: the reader matches it
/// character for character, and a model may answer with the dictionary form.
pub fn parse_lookup(raw: &str, term: &str) -> Result<GlossEntry> {
    let unusable = || bad("The model did not explain that word. Try again.");
    let reply: LookupReply = parse_reply(raw).ok_or_else(unusable)?;
    let term = term.trim();
    let meaning = reply.meaning.trim();
    if term.is_empty() || meaning.is_empty() {
        return Err(unusable());
    }
    Ok(GlossEntry {
        term: term.to_owned(),
        reading: non_blank(reply.reading.as_deref()).map(str::to_owned),
        meaning: meaning.to_owned(),
        explanation: non_blank(reply.explanation.as_deref()).map(str::to_owned),
    })
}

pub fn parse_translation(raw: &str) -> Result<String> {
    parse_reply::<TranslateReply>(raw)
        .map(|reply| reply.translation.trim().to_owned())
        .filter(|translation| !translation.is_empty())
        .ok_or_else(|| bad("The model did not translate that line. Try again."))
}

fn fixture(source: &str, vars: &[(&str, &str)]) -> String {
    let mut value: Value = serde_json::from_str(source).expect("a fixture is JSON");
    fill(&mut value, vars);
    fenced(&value)
}

fn mock_text(profile: &LearnerProfile, topic: Option<&str>) -> String {
    let source = if is_mandarin(&profile.target_language) {
        TEXT_ZH
    } else {
        TEXT_ES
    };
    let mut text: TextReply = serde_json::from_str(source).expect("a fixture is JSON");
    if let Some(topic) = non_blank(topic) {
        text.title = format!("{} ({topic})", text.title);
    }
    fenced(&serde_json::to_value(text).expect("a fixture serializes"))
}

/// Writes a text out of the learner's own words and stores it.
pub async fn write_text<T: Transport, S: Store>(
    llm: &Llm<T>,
    store: &S,
    args: &WriteTextArgs,
) -> Outcome<WrittenText> {
    let style = args.style.unwrap_or_default();
    let topic = non_blank(args.topic.as_deref());
    let brief: TextBrief = needed(store.ask("textBrief", json!([style])).await?, NO_PROFILE)?;
    llm.report(
        ProgressStepId::Request,
        match style {
            ReadingStyle::Standard => "Writing the text",
            ReadingStyle::MicroStory => "Writing your micro-story",
        },
    );
    let completion = llm
        .complete_or_mock(&generate_request(&brief, topic, style), || {
            mock_text(&brief.learner.profile, topic)
        })
        .await?;
    let ReadingTextDraft { title, segments } = parse_text(&completion.content)?;
    llm.report(ProgressStepId::Save, "Saving");
    let id = store
        .ask("addGeneratedText", json!([title, segments, topic]))
        .await?;
    Ok(WrittenText { id, title })
}

pub async fn look_up_word<T: Transport, S: Store>(
    llm: &Llm<T>,
    store: &S,
    args: &LookupWordArgs,
) -> Outcome<GlossEntry> {
    let learner = crate::learner(store).await?;
    let term = args.term.trim();
    let completion = llm
        .complete_or_mock(&lookup_request(&learner, args), || {
            fixture(LOOKUP_FIXTURE, &[("term", term)])
        })
        .await?;
    Ok(parse_lookup(&completion.content, term)?)
}

pub async fn translate_line<T: Transport, S: Store>(
    llm: &Llm<T>,
    store: &S,
    args: &TranslateLineArgs,
) -> Outcome<String> {
    let learner = crate::learner(store).await?;
    let completion = llm
        .complete_or_mock(&translate_request(&learner.profile, args), || {
            fixture(TRANSLATE_FIXTURE, &[("text", args.text.trim())])
        })
        .await?;
    Ok(parse_translation(&completion.content)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::fake::{live, Fake};
    use crate::testing::TestStore;
    use pollster::block_on;
    use sapling_challenges::brief::FocusWord;

    fn profile(target: &str) -> LearnerProfile {
        LearnerProfile {
            native_language: "English".into(),
            target_language: target.into(),
            about: None,
        }
    }

    /// A library that reads as elementary.
    const ELEMENTARY: usize = crate::ELEMENTARY_WORDS;

    fn user_payload(request: &ChatRequest) -> Value {
        match &request.messages[1] {
            Message::User(content) => serde_json::from_str(content).unwrap(),
            other => panic!("expected the user message, got {other:?}"),
        }
    }

    fn learner(word_count: usize) -> Learner {
        Learner {
            profile: profile("Spanish"),
            word_count,
        }
    }

    fn brief() -> TextBrief {
        TextBrief {
            learner: learner(ELEMENTARY),
            vocabulary: vec![],
            focus: vec![],
            known_count: 0,
        }
    }

    fn standard(brief: &TextBrief, topic: Option<&str>) -> ChatRequest {
        generate_request(brief, topic, ReadingStyle::Standard)
    }

    #[test]
    fn the_generate_payload_is_capped_and_ordered() {
        let mut args = brief();
        args.learner.profile.about = Some(format!("  {}  ", "a".repeat(600)));
        args.vocabulary = vec![" gato ".into(), "Gato".into(), "".into(), "perro".into()];
        args.focus = (0..2)
            .map(|i| FocusWord {
                term: format!("w{i}"),
                meaning: "m".into(),
            })
            .collect();

        let request = standard(&args, Some(&format!(" {} ", "t".repeat(200))));
        let payload = user_payload(&request);
        let keys: Vec<&str> = payload
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            [
                "native",
                "target",
                "level",
                "sentenceCount",
                "topic",
                "about",
                "focus",
                "vocabulary"
            ]
        );
        assert_eq!(payload["level"], "elementary");
        assert_eq!(payload["sentenceCount"], 8);
        assert_eq!(payload["topic"].as_str().unwrap().len(), MAX_TOPIC_CHARS);
        assert_eq!(payload["about"].as_str().unwrap().len(), MAX_ABOUT_CHARS);
        assert_eq!(payload["vocabulary"], json!(["gato", "perro"]));
        assert_eq!(payload["focus"].as_array().unwrap().len(), 2);
        assert_eq!(payload["focus"][0], json!({ "t": "w0", "m": "m" }));
        assert_eq!(request.temperature, Some(0.9));
    }

    #[test]
    fn blank_optionals_stay_out_of_the_payload() {
        let mut args = brief();
        args.learner.profile.about = Some("".into());
        let payload = user_payload(&standard(&args, Some("  ")));
        assert!(payload.get("topic").is_none());
        assert!(payload.get("about").is_none());

        let lookup = user_payload(&lookup_request(
            &learner(ELEMENTARY),
            &LookupWordArgs {
                term: " gato ".into(),
                sentence: " El gato duerme. ".into(),
                title: Some(" ".into()),
            },
        ));
        assert_eq!(
            lookup,
            json!({ "native": "English", "target": "Spanish", "level": "elementary", "term": "gato", "sentence": "El gato duerme." })
        );
    }

    #[test]
    fn the_system_prompts_are_static() {
        let mut other = brief();
        other.learner.profile = profile("Mandarin");
        assert_eq!(
            standard(&brief(), None).messages[0],
            standard(&other, Some("trains")).messages[0]
        );
    }

    #[test]
    fn the_level_and_length_follow_the_library() {
        let at = |word_count: usize| {
            let mut args = brief();
            args.learner = learner(word_count);
            let payload = user_payload(&standard(&args, None));
            (payload["level"].clone(), payload["sentenceCount"].clone())
        };
        assert_eq!(at(0), (json!("beginner"), json!(6)));
        assert_eq!(
            at(crate::INTERMEDIATE_WORDS),
            (json!("intermediate"), json!(10))
        );
        assert_eq!(at(crate::ADVANCED_WORDS), (json!("advanced"), json!(12)));

        let lookup = user_payload(&lookup_request(
            &learner(crate::ADVANCED_WORDS),
            &LookupWordArgs {
                term: "gato".into(),
                sentence: "El gato duerme.".into(),
                title: None,
            },
        ));
        assert_eq!(lookup["level"], "advanced");
        assert!(!GENERATE_PROMPT.contains("interests"));
    }

    #[test]
    fn micro_story_sets_style_and_shorter_sentence_count() {
        let mut args = brief();
        args.learner = learner(crate::ADVANCED_WORDS);
        let payload = user_payload(&generate_request(&args, None, ReadingStyle::MicroStory));
        assert_eq!(payload["style"], "micro-story");
        assert_eq!(payload["sentenceCount"], 8);

        // Standard style is omitted from the payload, matching the default.
        let standard = user_payload(&standard(&args, None));
        assert!(standard.get("style").is_none());
        assert_eq!(standard["sentenceCount"], 12);
    }

    #[test]
    fn a_text_drops_blank_paragraphs_and_needs_one() {
        let draft =
            parse_text(r#"{"title":" T ","paragraphs":[" Uno. ","","  ","Dos."]}"#).unwrap();
        assert_eq!(draft.title, "T");
        let texts: Vec<&str> = draft.segments.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, ["Uno.", "Dos."]);
        assert!(draft.segments.iter().all(|s| s.start.is_none()));

        assert!(parse_text(r#"{"title":"T","paragraphs":[" "]}"#).is_err());
        assert!(parse_text(r#"{"title":"T"}"#).is_err());
        assert_eq!(
            parse_text("no json").unwrap_err().kind,
            ErrorKind::BadResponse
        );
    }

    #[test]
    fn a_lookup_keeps_the_asked_term_and_drops_blanks() {
        let entry = parse_lookup(
            r#"{"term":"comer","reading":null,"meaning":" to eat ","explanation":"  "}"#,
            " comí ",
        )
        .unwrap();
        assert_eq!(
            entry,
            GlossEntry {
                term: "comí".into(),
                reading: None,
                meaning: "to eat".into(),
                explanation: None
            }
        );
        let entry = parse_lookup(
            r#"{"term":"吃","reading":"chī","meaning":"eat","explanation":"Here: a meal."}"#,
            "吃",
        )
        .unwrap();
        assert_eq!(entry.reading.as_deref(), Some("chī"));
        assert_eq!(entry.explanation.as_deref(), Some("Here: a meal."));
        assert!(parse_lookup(r#"{"term":"x","meaning":" "}"#, "x").is_err());
    }

    #[test]
    fn a_translation_is_trimmed_and_never_blank() {
        assert_eq!(
            parse_translation(r#"{"translation":" Hi. "}"#).unwrap(),
            "Hi."
        );
        assert!(parse_translation(r#"{"translation":""}"#).is_err());
        assert!(parse_translation("{}").is_err());
    }

    #[test]
    fn a_written_text_lands_in_the_library_with_its_topic() {
        let fake = Fake::default();
        let mock = Llm::new(&fake, None);
        let store = TestStore::new("Spanish");
        let text = block_on(write_text(&mock, &store, &WriteTextArgs::default())).unwrap();
        assert_eq!(text.title, "Una mesa para dos");
        let stored = store.core("getText", json!([text.id]));
        assert_eq!(stored["segments"].as_array().unwrap().len(), 4);
        assert_eq!(stored["source"], "generated");
        assert!(stored.get("topic").is_none());

        let args = WriteTextArgs {
            topic: Some(" food ".into()),
            style: Some(ReadingStyle::MicroStory),
        };
        let mandarin = TestStore::new("Chinese (Mandarin)");
        let text = block_on(write_text(&mock, &mandarin, &args)).unwrap();
        assert_eq!(text.title, "一张两个人的桌子 (food)");
        assert_eq!(mandarin.core("getText", json!([text.id]))["topic"], "food");
    }

    #[test]
    fn a_text_is_asked_for_from_the_learners_own_words() {
        let store = TestStore::new("Spanish");
        store.word("gato", None);
        let fake = Fake::replying(r#"{"title":"T","paragraphs":["Un gato."]}"#);
        block_on(write_text(&live(&fake), &store, &WriteTextArgs::default())).unwrap();
        let asked = fake.body(0)["messages"][1]["content"].clone();
        let asked: Value = serde_json::from_str(asked.as_str().unwrap()).unwrap();
        assert_eq!(asked["vocabulary"], json!(["gato"]));
        assert_eq!(
            asked["focus"],
            json!([{ "t": "gato", "m": "meaning of gato" }])
        );
    }

    #[test]
    fn the_mock_goes_through_the_parsers() {
        let fake = Fake::default();
        let mock = Llm::new(&fake, None);
        let store = TestStore::new("Spanish");
        let args = LookupWordArgs {
            term: " \"mesa\" ".into(),
            sentence: "Una mesa.".into(),
            title: None,
        };
        let entry = block_on(look_up_word(&mock, &store, &args)).unwrap();
        assert_eq!(entry.term, "\"mesa\"");
        assert_eq!(entry.meaning, "(meaning of \"\"mesa\"\")");
        assert_eq!(
            entry.explanation.as_deref(),
            Some("(how \"\"mesa\"\" is used in this sentence)")
        );

        let args = TranslateLineArgs {
            text: " Hola. ".into(),
            title: None,
        };
        let line = block_on(translate_line(&mock, &store, &args)).unwrap();
        assert_eq!(line, "(translation of \"Hola.\")");
    }

    #[test]
    fn a_live_call_sends_the_prompt_and_parses_the_reply() {
        let fake = Fake::replying("```json\n{\"translation\":\"Hello.\"}\n```");
        let llm = live(&fake);
        let args = TranslateLineArgs {
            text: "Hola.".into(),
            title: Some("Saludos".into()),
        };
        let line = block_on(translate_line(&llm, &TestStore::new("Spanish"), &args)).unwrap();
        assert_eq!(line, "Hello.");

        let body = fake.body(0);
        assert_eq!(body["messages"][0]["content"], TRANSLATE_PROMPT.trim_end());
        assert_eq!(
            body["response_format"]["json_schema"]["name"],
            "reading_translation"
        );
        assert_eq!(
            body["response_format"]["json_schema"]["schema"]["required"],
            json!(["translation"])
        );
        assert_eq!(llm.usage().requests, 1);
    }
}
