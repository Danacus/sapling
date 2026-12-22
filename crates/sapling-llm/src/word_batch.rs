//! A grid of words for "Check what you know", harder or easier than the last
//! one by how many of it were tapped. The model repeats itself whatever
//! `exclude` says, so the reply is filtered.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use ts_rs::TS;

use sapling_challenges::vocabulary::{NewWord, Taken};
use sapling_domain::types::{KnowledgeItem, Level};

use crate::client::{ChatRequest, ErrorKind, Llm, LlmError, Message, Result, Transport};
use crate::json::{fenced, parse_reply, strict_schema};
use crate::reading::MAX_TOPIC_CHARS;
use crate::text::term_key;
use crate::{
    is_mandarin, level_for, non_blank, truncated, Learner, Outcome, Store, MAX_ABOUT_CHARS,
};

const PROMPT: &str = include_str!("../prompts/word-batch.txt");
const WORDS_ES: &str = include_str!("../fixtures/word-batch-es.json");
const WORDS_ZH: &str = include_str!("../fixtures/word-batch-zh.json");

/// Tiles in one check grid.
const GRID_SIZE: usize = 20;
/// Twice the grid: room for the filter to drop half.
const CHECK_COUNT: usize = 40;
const STARTER_COUNT: usize = 12;
/// The newest terms `exclude` carries, so a huge library costs a bounded prompt.
const MAX_EXCLUDE_WORDS: usize = 2000;
/// Calls one grid may take before it is shown short.
const MAX_FETCHES: usize = 3;
/// Share tapped from which the next grid steps harder.
const HARDER_AT: f64 = 0.7;
/// Share tapped below which the next grid steps easier.
const EASIER_BELOW: f64 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum CheckStep {
    /// The very most common words.
    Start,
    Harder,
    Same,
    Easier,
}

/// The grid just answered.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
pub struct LastGrid {
    pub shown: usize,
    pub tapped: usize,
}

#[derive(Debug, Clone, Default, Deserialize, TS)]
pub struct WordGridArgs {
    /// A dozen beginner words around this instead of everyday ones.
    #[serde(default)]
    #[ts(optional)]
    pub topic: Option<String>,
    /// Every word shown this run, oldest first: none is offered again.
    pub shown: Vec<NewWord>,
    #[serde(default)]
    #[ts(optional)]
    pub last: Option<LastGrid>,
}

enum Ask<'a> {
    Check(CheckStep),
    Starter(&'a str),
}

struct Batch<'a> {
    learner: &'a Learner,
    ask: Ask<'a>,
    /// Every term held or shown, newest last.
    exclude: Vec<&'a str>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
struct ReplyWord {
    term: String,
    reading: Option<String>,
    meaning: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
struct Reply {
    words: Vec<ReplyWord>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Payload<'a> {
    native: &'a str,
    target: &'a str,
    level: Level,
    mode: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    step: Option<CheckStep>,
    #[serde(skip_serializing_if = "Option::is_none")]
    topic: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    about: Option<String>,
    count: usize,
    // Last: it is what differs from one batch to the next.
    exclude: Vec<&'a str>,
}

/// The non-blank terms, each once at its last place; the newest of them.
fn excluded<'a>(terms: impl DoubleEndedIterator<Item = &'a str>) -> Vec<&'a str> {
    let mut seen = std::collections::HashSet::new();
    let mut terms: Vec<&str> = terms
        .rev()
        .map(str::trim)
        .filter(|term| !term.is_empty() && seen.insert(term_key(term)))
        .take(MAX_EXCLUDE_WORDS)
        .collect();
    terms.reverse();
    terms
}

/// Common words would nearly all be filtered out of a library that has some.
fn next_step(last: Option<LastGrid>, word_count: usize) -> CheckStep {
    match last {
        None if word_count == 0 => CheckStep::Start,
        None | Some(LastGrid { shown: 0, .. }) => CheckStep::Same,
        Some(LastGrid { shown, tapped }) => match tapped as f64 / shown as f64 {
            share if share >= HARDER_AT => CheckStep::Harder,
            share if share < EASIER_BELOW => CheckStep::Easier,
            _ => CheckStep::Same,
        },
    }
}

fn request(batch: &Batch) -> ChatRequest {
    let profile = &batch.learner.profile;
    let (mode, step, topic, count) = match batch.ask {
        Ask::Check(step) => ("check", Some(step), None, CHECK_COUNT),
        Ask::Starter(topic) => ("starter", None, Some(topic), STARTER_COUNT),
    };
    let payload = Payload {
        native: &profile.native_language,
        target: &profile.target_language,
        level: level_for(batch.learner.word_count),
        mode,
        step,
        topic: topic.map(|topic| truncated(topic, MAX_TOPIC_CHARS)),
        about: non_blank(profile.about.as_deref()).map(|about| truncated(about, MAX_ABOUT_CHARS)),
        count,
        exclude: batch.exclude.clone(),
    };
    ChatRequest {
        messages: vec![
            Message::System(PROMPT.trim_end().to_owned()),
            Message::User(serde_json::to_string(&payload).expect("a payload serializes")),
        ],
        schema: Some(("word_batch".to_owned(), strict_schema::<Reply>())),
        temperature: Some(0.7),
        ..ChatRequest::default()
    }
}

/// Leniently: an entry that is not a word with a meaning is dropped, not the
/// batch; only a reply with no usable word at all is an error.
fn parse(raw: &str) -> Result<Vec<NewWord>> {
    let unusable = || {
        LlmError::new(
            ErrorKind::BadResponse,
            "The model did not list any words. Try again.",
        )
    };
    let reply: Value = parse_reply(raw).ok_or_else(unusable)?;
    let entries = reply
        .get("words")
        .and_then(Value::as_array)
        .ok_or_else(unusable)?;
    let mut seen = std::collections::HashSet::new();
    let words: Vec<NewWord> = entries
        .iter()
        .filter_map(|entry| {
            let text = |key: &str| non_blank(entry.get(key).and_then(Value::as_str));
            let term = text("term")?;
            let meaning = text("meaning")?;
            seen.insert(term_key(term)).then(|| NewWord {
                term: term.to_owned(),
                meaning: meaning.to_owned(),
                romanization: text("reading").map(str::to_owned),
                notes: None,
                kind: None,
            })
        })
        .collect();
    if words.is_empty() {
        return Err(unusable());
    }
    Ok(words)
}

/// A window onto a fixed list that moves the way a live batch would: a step
/// easier backs up into words already shown, which exercises the filter.
fn mock(batch: &Batch) -> String {
    let source = if is_mandarin(&batch.learner.profile.target_language) {
        WORDS_ZH
    } else {
        WORDS_ES
    };
    let pool: Reply = serde_json::from_str(source).expect("a fixture is JSON");
    let len = pool.words.len();
    let place = |term: &&str| {
        let key = term_key(term);
        pool.words
            .iter()
            .position(|word| term_key(&word.term) == key)
    };
    let (start, count) = match batch.ask {
        Ask::Starter(topic) => (topic.bytes().map(usize::from).sum(), STARTER_COUNT),
        Ask::Check(step) => {
            let after = batch
                .exclude
                .iter()
                .rev()
                .find_map(place)
                .map_or(0, |at| at + 1);
            let start = match step {
                CheckStep::Start | CheckStep::Same => after,
                CheckStep::Harder => after + 5,
                CheckStep::Easier => after + len - 5,
            };
            (start, CHECK_COUNT)
        }
    };
    let words: Vec<&ReplyWord> = (0..count.min(len))
        .map(|i| &pool.words[(start + i) % len])
        .collect();
    fenced(&json!({ "words": words }))
}

/// One grid of words the learner neither has nor was shown, over a few calls. A
/// later call that fails leaves a short grid.
pub async fn word_grid<T: Transport, S: Store>(
    llm: &Llm<T>,
    store: &S,
    args: &WordGridArgs,
) -> Outcome<Vec<NewWord>> {
    let learner = crate::learner(store).await?;
    let mut library: Vec<KnowledgeItem> = store.ask("getAllItems", json!([])).await?;
    library.sort_by(|a, b| a.introduced_at.total_cmp(&b.introduced_at));
    let topic = non_blank(args.topic.as_deref());
    let limit = topic.map_or(GRID_SIZE, |_| STARTER_COUNT);

    let held = library
        .iter()
        .map(|item| (item.term.as_str(), item.romanization.as_deref()));
    let shown = args
        .shown
        .iter()
        .map(|word| (word.term.as_str(), word.romanization.as_deref()));
    let mut taken = Taken::of(held.chain(shown));
    let mut grid: Vec<NewWord> = Vec::new();
    let mut listed: Vec<NewWord> = Vec::new();
    for _ in 0..MAX_FETCHES {
        let terms = library.iter().map(|item| item.term.as_str());
        let batch = Batch {
            learner: &learner,
            ask: match topic {
                Some(topic) => Ask::Starter(topic),
                None => Ask::Check(next_step(args.last, library.len())),
            },
            exclude: excluded(
                terms.chain(args.shown.iter().chain(&listed).map(|w| w.term.as_str())),
            ),
        };
        let words = llm
            .complete_or_mock(&request(&batch), || mock(&batch))
            .await
            .and_then(|completion| parse(&completion.content));
        let words = match words {
            Ok(words) => words,
            Err(error) if grid.is_empty() || error.kind == ErrorKind::Cancelled => {
                return Err(error.into())
            }
            Err(_) => break,
        };
        for word in &words {
            if grid.len() < limit && taken.claim(&word.term, word.romanization.as_deref()) {
                grid.push(word.clone());
            }
        }
        if grid.len() >= limit {
            break;
        }
        listed.extend(words);
    }
    if grid.is_empty() {
        return Err(LlmError::new(
            ErrorKind::BadResponse,
            "No new words came back this time. Try again.",
        )
        .into());
    }
    Ok(grid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::fake::{live, ok, Fake};
    use crate::testing::TestStore;
    use crate::LearnerProfile;
    use pollster::block_on;

    fn learner(word_count: usize) -> Learner {
        Learner {
            profile: LearnerProfile {
                native_language: "English".into(),
                target_language: "Spanish".into(),
                about: None,
            },
            word_count,
        }
    }

    fn payload(batch: &Batch) -> Value {
        match &request(batch).messages[1] {
            Message::User(content) => serde_json::from_str(content).unwrap(),
            other => panic!("expected the user message, got {other:?}"),
        }
    }

    fn word(term: &str) -> NewWord {
        NewWord {
            term: term.into(),
            meaning: "m".into(),
            romanization: None,
            notes: None,
            kind: None,
        }
    }

    fn listing(terms: &[String]) -> std::result::Result<crate::HttpResponse, String> {
        let words: Vec<Value> = terms
            .iter()
            .map(|term| json!({ "term": term, "meaning": "m" }))
            .collect();
        let content = json!({ "words": words }).to_string();
        Ok(ok(
            json!({ "choices": [{ "message": { "content": content } }] }),
        ))
    }

    fn many(prefix: &str, n: usize) -> Vec<String> {
        (0..n).map(|i| format!("{prefix}{i}")).collect()
    }

    fn asked(fake: &Fake, call: usize) -> Value {
        let body = fake.body(call);
        serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap()
    }

    fn terms(words: &[NewWord]) -> Vec<&str> {
        words.iter().map(|word| word.term.as_str()).collect()
    }

    #[test]
    fn the_share_tapped_picks_the_step() {
        let step = |tapped, shown| next_step(Some(LastGrid { shown, tapped }), 9);
        assert_eq!(step(14, 20), CheckStep::Harder);
        assert_eq!(step(13, 20), CheckStep::Same);
        assert_eq!(step(6, 20), CheckStep::Same);
        assert_eq!(step(5, 20), CheckStep::Easier);
        assert_eq!(step(0, 0), CheckStep::Same);
        assert_eq!(next_step(None, 0), CheckStep::Start);
        assert_eq!(next_step(None, 1), CheckStep::Same);
    }

    #[test]
    fn exclude_keeps_the_newest_terms_once_at_their_last_place() {
        let terms = [" casa ", "perro", "", "Casa", "gato", "PERRO"];
        assert_eq!(excluded(terms.into_iter()), ["Casa", "gato", "PERRO"]);
        let long = many("w", MAX_EXCLUDE_WORDS + 500);
        let kept = excluded(long.iter().map(String::as_str));
        assert_eq!(kept.len(), MAX_EXCLUDE_WORDS);
        assert_eq!(kept[0], "w500");
    }

    #[test]
    fn a_check_carries_its_step_and_a_starter_its_topic() {
        let mut learner = learner(crate::INTERMEDIATE_WORDS);
        learner.profile.about = Some(format!(" {} ", "a".repeat(600)));
        let check = payload(&Batch {
            learner: &learner,
            ask: Ask::Check(CheckStep::Harder),
            exclude: vec!["casa"],
        });
        let keys: Vec<&String> = check.as_object().unwrap().keys().collect();
        assert_eq!(
            keys,
            ["native", "target", "level", "mode", "step", "about", "count", "exclude"]
        );
        assert_eq!(
            (&check["level"], &check["step"]),
            (&json!("intermediate"), &json!("harder"))
        );
        assert_eq!(check["about"].as_str().unwrap().len(), MAX_ABOUT_CHARS);

        let topic = "t".repeat(200);
        let starter = payload(&Batch {
            learner: &learner,
            ask: Ask::Starter(&topic),
            exclude: vec!["casa"],
        });
        assert!(starter.get("step").is_none());
        assert_eq!(starter["mode"], "starter");
        assert_eq!(starter["topic"].as_str().unwrap().len(), MAX_TOPIC_CHARS);
        assert_eq!(starter["exclude"], json!(["casa"]));
    }

    #[test]
    fn a_reply_drops_malformed_and_repeated_entries_not_the_batch() {
        let words = parse(
            r#"Here: {"words":[
                {"term":" casa ","reading":null,"meaning":" house "},
                {"term":"","meaning":"blank"},
                {"term":"perro"},
                {"term":"gato","meaning":"  "},
                "nope",
                {"term":"Casa","reading":null,"meaning":"home"},
                {"term":"吃","reading":" chī ","meaning":"to eat"},
                {"term":"喝","reading":"","meaning":"to drink"}
            ]}"#,
        )
        .unwrap();
        assert_eq!(
            json!(words),
            json!([
                { "term": "casa", "meaning": "house" },
                { "term": "吃", "meaning": "to eat", "romanization": "chī" },
                { "term": "喝", "meaning": "to drink" },
            ])
        );
        for raw in [r#"{"words":[{"term":"x"}]}"#, r#"{"words":"casa"}"#, "no"] {
            assert_eq!(parse(raw).unwrap_err().kind, ErrorKind::BadResponse);
        }
    }

    #[test]
    fn a_grid_excludes_the_library_then_the_run_then_every_earlier_reply() {
        let store = TestStore::new("Spanish");
        store.word("a", None);
        store.word("b", None);
        let reply =
            |list: &[&str]| listing(&list.iter().map(|t| t.to_string()).collect::<Vec<_>>());
        let fake = Fake::new(vec![
            reply(&["a", "d", "e"]),
            reply(&["d", "f"]),
            listing(&many("w", 30)),
        ]);
        let args = WordGridArgs {
            topic: None,
            shown: vec![word("c"), word("A")],
            last: Some(LastGrid {
                shown: 20,
                tapped: 20,
            }),
        };
        let grid = block_on(word_grid(&live(&fake), &store, &args)).unwrap();
        assert_eq!(grid.len(), GRID_SIZE);
        assert_eq!(terms(&grid)[..4], ["d", "e", "f", "w0"]);
        assert_eq!(asked(&fake, 0)["exclude"], json!(["b", "c", "A"]));
        assert_eq!(asked(&fake, 0)["step"], "harder");
        assert_eq!(
            asked(&fake, 2)["exclude"],
            json!(["b", "c", "a", "e", "d", "f"])
        );
        assert_eq!(fake.requests.borrow().len(), MAX_FETCHES);
    }

    #[test]
    fn a_later_failure_leaves_a_short_grid_but_a_cancel_or_nothing_new_does_not() {
        let store = TestStore::new("Spanish");
        store.word("casa", None);
        let args = WordGridArgs::default();
        let run = |replies| {
            let fake = Fake::new(replies);
            block_on(word_grid(&live(&fake), &store, &args))
        };
        let some = || listing(&many("w", 3));
        assert_eq!(run(vec![some(), Err("offline".into())]).unwrap().len(), 3);
        assert!(run(vec![some(), Err(crate::client::CANCELLED.into())]).is_err());
        assert!(run(vec![Err("offline".into())]).is_err());
        let known = || listing(&["Casa".to_owned()]);
        let error = run(vec![known(), known(), known()]).unwrap_err();
        assert!(error.message().starts_with("No new words"));
    }

    #[test]
    fn the_mock_gives_new_words_grid_after_grid() {
        let store = TestStore::new("Spanish");
        let fake = Fake::default();
        let mock = Llm::new(&fake, None);
        let mut args = WordGridArgs::default();
        let first = block_on(word_grid(&mock, &store, &args)).unwrap();
        assert_eq!(terms(&first)[..3], ["casa", "agua", "comer"]);
        args.shown = first.clone();
        args.last = Some(LastGrid {
            shown: first.len(),
            tapped: 0,
        });
        let second = block_on(word_grid(&mock, &store, &args)).unwrap();
        assert!(second.iter().all(|word| !first.contains(word)));

        let starter = |topic: &str| {
            let args = WordGridArgs {
                topic: Some(topic.into()),
                ..WordGridArgs::default()
            };
            block_on(word_grid(&mock, &store, &args)).unwrap()
        };
        assert_eq!(starter("food").len(), STARTER_COUNT);
        assert_ne!(starter("food"), starter("travel"));
    }
}
