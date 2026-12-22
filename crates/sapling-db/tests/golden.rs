//! The golden fixtures (`src/lib/db/fixtures/README.md`), run natively as
//! `golden.test.ts` runs them through wasm.
//!
//! Whole-valued numbers compare as integers, as `expected.json` was written by
//! JavaScript, and the model's floats with a tolerance.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde::Deserialize;
use serde_json::{json, Map, Value};

use sapling_db::{Core, SqlValue};
use sapling_domain::objects::ContentObject;
use sapling_domain::Utc;
use sapling_store::rusqlite_sql::RusqliteSql;

const PENDING_LIMIT: i64 = 100;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    device_id: String,
    now: f64,
    order_free: bool,
}

#[derive(Deserialize)]
struct FixtureFile {
    meta: Meta,
    events: Vec<Value>,
}

struct Fixture {
    name: String,
    dir: PathBuf,
    meta: Meta,
    events: Vec<Value>,
    /// `objects.json`: hash → bytes, stored after the log is applied.
    objects: Vec<ContentObject>,
}

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/lib/db/fixtures")
}

fn load_fixtures() -> Vec<Fixture> {
    let mut fixtures: Vec<Fixture> = fs::read_dir(fixtures_dir())
        .expect("fixtures directory")
        .filter_map(|entry| {
            let entry = entry.ok()?;
            if !entry.file_type().ok()?.is_dir() {
                return None;
            }
            let dir = entry.path();
            let file: FixtureFile =
                serde_json::from_str(&fs::read_to_string(dir.join("events.json")).ok()?)
                    .expect("events.json parses");
            let objects = match fs::read_to_string(dir.join("objects.json")) {
                Ok(text) => serde_json::from_str::<Map<String, Value>>(&text)
                    .expect("objects.json parses")
                    .into_iter()
                    .map(|(hash, bytes)| ContentObject {
                        hash,
                        bytes: bytes.as_str().expect("an object is a string").to_owned(),
                    })
                    .collect(),
                Err(_) => Vec::new(),
            };
            Some(Fixture {
                name: entry.file_name().to_string_lossy().into_owned(),
                dir,
                meta: file.meta,
                events: file.events,
                objects,
            })
        })
        .collect();
    fixtures.sort_by(|a, b| a.name.cmp(&b.name));
    fixtures
}

fn fresh(fixture: &Fixture) -> Core {
    let now = fixture.meta.now;
    let counter = Rc::new(Cell::new(0u64));
    let ids = move || {
        counter.set(counter.get() + 1);
        format!("local-{}", counter.get())
    };
    Core::open(
        Box::new(RusqliteSql::in_memory().expect("in-memory sqlite")),
        fixture.meta.device_id.clone(),
        move || now,
        ids,
        Utc,
    )
    .expect("schema applies")
}

/// The fixture's objects, stored the way a sync fetch stores them — after the
/// log, so a text that names one becomes readable with no rebuild.
fn hold_objects(core: &Core, fixture: &Fixture) {
    let accepted = core.put_objects(&fixture.objects).expect("put_objects");
    assert_eq!(
        accepted,
        fixture.objects.len(),
        "{}: an object in objects.json does not verify",
        fixture.name
    );
}

fn applied(fixture: &Fixture, events: &[Value]) -> (Core, usize) {
    let core = fresh(fixture);
    let count = core.apply_remote(events).expect("apply_remote");
    hold_objects(&core, fixture);
    (core, count)
}

/* ---- Probing, exactly as golden.test.ts does ------------------------------ */

fn field<'a>(payload: &'a Value, key: &str) -> Option<&'a str> {
    payload.get(key)?.as_str()
}

fn unique<'a>(values: impl Iterator<Item = Option<&'a str>>) -> Vec<String> {
    values
        .flatten()
        .map(str::to_owned)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

struct Ids {
    items: Vec<String>,
    terms: Vec<String>,
    texts: Vec<String>,
    conversations: Vec<String>,
}

fn ids_in(events: &[Value]) -> Ids {
    let of = |types: &'static [&'static str], key: &'static str| {
        events
            .iter()
            .filter(move |e| types.contains(&e["type"].as_str().unwrap_or("")))
            .map(move |e| field(&e["payload"], key))
    };
    Ids {
        items: unique(of(&["itemAdded"], "id").chain(of(
            &[
                "itemReviewed",
                "reviewAmended",
                "itemUpdated",
                "itemDeleted",
            ],
            "itemId",
        ))),
        terms: unique(of(&["itemAdded"], "term")),
        texts: unique(of(&["textAdded"], "id").chain(of(
            &[
                "textDeleted",
                "textRevised",
                "textMediaSet",
                "wordLookedUp",
                "studied",
            ],
            "textId",
        ))),
        conversations: unique(
            of(&["conversationStarted"], "id")
                .chain(of(&["turnAdded", "conversationDeleted"], "conversationId")),
        ),
    }
}

fn to_value<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("reads serialise")
}

fn by_id(mut rows: Vec<Value>) -> Value {
    rows.sort_by(|a, b| {
        a["id"]
            .as_str()
            .unwrap_or("")
            .cmp(b["id"].as_str().unwrap_or(""))
    });
    Value::Array(rows)
}

/// Every row of a table no method reads out whole; `content` and `fsrsCard` are JSON.
fn table(core: &Core, from: &str) -> Value {
    let rows = core
        .query(&format!("SELECT * FROM {from}"), &[])
        .expect("a table");
    let cell = |name: &str, value: &SqlValue| match value {
        SqlValue::Null => Value::Null,
        SqlValue::Integer(i) => json!(i),
        SqlValue::Real(f) => json!(f),
        SqlValue::Text(s) if matches!(name, "content" | "fsrsCard") => {
            serde_json::from_str(s).expect("JSON")
        }
        SqlValue::Text(s) => json!(s),
    };
    rows.iter()
        .map(|row| {
            let columns = row.columns().map(|(k, v)| (k.to_owned(), cell(k, v)));
            Value::Object(columns.collect())
        })
        .collect()
}

fn by_key<T: serde::Serialize>(ids: &[String], read: impl Fn(&str) -> Option<T>) -> Value {
    let mut map = Map::new();
    for id in ids {
        map.insert(id.clone(), read(id).map(to_value).unwrap_or(Value::Null));
    }
    Value::Object(map)
}

/// `value` with every whole-valued number as an integer — the one number
/// JavaScript would read out of either `1` or `1.0`.
fn canonical(value: Value) -> Value {
    match value {
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 9e15 => Value::from(f as i64),
            _ => Value::Number(n),
        },
        Value::Array(items) => Value::Array(items.into_iter().map(canonical).collect()),
        Value::Object(entries) => Value::Object(
            entries
                .into_iter()
                .map(|(key, item)| (key, canonical(item)))
                .collect(),
        ),
        other => other,
    }
}

fn probe(core: &Core, events: &[Value]) -> Value {
    let ids = ids_in(events);
    let all = by_id(
        core.get_all_items()
            .expect("get_all_items")
            .into_iter()
            .map(to_value)
            .collect(),
    );
    let mut known = core.get_known_terms().expect("get_known_terms");
    known.sort();
    let mut reads = json!({
        "getAllItems": all,
        "getItem": by_key(&ids.items, |id| core.get_item(id).expect("get_item")),
        "tables": {
            "challenges": table(core, "challenges ORDER BY id"),
            "results": table(core, "results ORDER BY id"),
            "ratings": table(core, "difficultyParts ORDER BY key"),
            "writeCards": table(core, "cards WHERE template = 'write' ORDER BY id"),
        },
        "activity": core.activity().expect("activity"),
        "studySessions": core.study_sessions(0.0).expect("study_sessions"),
        "getTexts": core.get_texts().expect("get_texts"),
        "getText": by_key(&ids.texts, |id| core.get_text(id).expect("get_text")),
        "missingObjects": core.missing_objects().expect("missing_objects"),
        "writingSession": core.writing_session(None).expect("writing_session"),
        "getReviewSettings": core.get_review_settings().expect("get_review_settings"),
        "reviewQueue": core.review_queue().expect("review_queue"),
        "reviewDecks": core.review_decks().expect("review_decks"),
        "clipsFor": by_key(&ids.terms, |term| Some(core.clips_for(&[term.to_owned()], None).expect("clips_for"))),
        "getKnownTerms": known,
        "getConversations": core.get_conversations().expect("get_conversations"),
        "getConversation": by_key(&ids.conversations, |id| core.get_conversation(id).expect("get_conversation")),
        "exportData": serde_json::from_str::<Value>(&core.export_data().expect("export_data")).expect("export parses"),
        "pendingEvents": core.pending_events(PENDING_LIMIT).expect("pending_events"),
        "getPullCursor": core.get_pull_cursor().expect("get_pull_cursor"),
    });
    // `JSON.stringify` drops a key whose value is `undefined`, so a missing
    // profile is an absent key in `expected.json`, not a `null`.
    if let Some(profile) = core.get_profile().expect("get_profile") {
        let object = reads.as_object_mut().expect("probe is an object");
        object.shift_insert(0, "getProfile".to_owned(), to_value(profile));
        let home = core.home(true).expect("home").expect("a profile is there");
        object.insert("home".to_owned(), to_value(home));
    }
    canonical(reads)
}

/// The reads that are data. Sync bookkeeping differs, by design, on a core that imported the log.
fn data_only(mut reads: Value) -> Value {
    let object = reads.as_object_mut().expect("probe is an object");
    object.remove("pendingEvents");
    object.remove("getPullCursor");
    reads
}

/// How far apart the model's floats may be, relative to their magnitude.
const MODEL_TOLERANCE: f64 = 1e-4;

/// The numbers that come out of the `f32` model. `due` is not one and must
/// match exactly.
const MODEL_FLOATS: [&str; 4] = [".stability", ".difficulty", ".retrievability", ".strength"];

/// The difficulty model's ratings, learned from the stabilities the `f32`
/// model computed.
const LEARNED_RATINGS: &str = "$.tables.ratings[";

/// Whether `path` names a model float, and these two are close enough.
fn model_floats_agree(path: &str, a: &Value, b: &Value) -> bool {
    if !MODEL_FLOATS.iter().any(|field| path.ends_with(field)) && !path.starts_with(LEARNED_RATINGS)
    {
        return false;
    }
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => (x - y).abs() <= MODEL_TOLERANCE * x.abs().max(y.abs()),
        _ => false,
    }
}

/// The first path where two JSON values differ, for a failure message that says where to look.
fn first_difference(a: &Value, b: &Value, path: &str) -> Option<String> {
    if model_floats_agree(path, a, b) {
        return None;
    }
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let keys: BTreeSet<&String> = x.keys().chain(y.keys()).collect();
            keys.into_iter()
                .find_map(|key| match (x.get(key), y.get(key)) {
                    (Some(p), Some(q)) => first_difference(p, q, &format!("{path}.{key}")),
                    (Some(_), None) => Some(format!("{path}.{key}: present in first only")),
                    (None, Some(_)) => Some(format!("{path}.{key}: present in second only")),
                    (None, None) => None,
                })
        }
        (Value::Array(x), Value::Array(y)) => {
            if x.len() != y.len() {
                return Some(format!("{path}: {} vs {} elements", x.len(), y.len()));
            }
            x.iter()
                .zip(y)
                .enumerate()
                .find_map(|(i, (p, q))| first_difference(p, q, &format!("{path}[{i}]")))
        }
        _ if a == b => None,
        _ => Some(format!("{path}: {a} vs {b}")),
    }
}

fn assert_same(actual: &Value, expected: &Value, what: &str) {
    if let Some(difference) = first_difference(actual, expected, "$") {
        panic!("{what}: first difference at {difference}");
    }
}

/* ---- The checks ------------------------------------------------------------ */

#[test]
fn has_fixtures_to_run() {
    assert!(
        !load_fixtures().is_empty(),
        "no fixtures under {}",
        fixtures_dir().display()
    );
}

/// Every row reaches the log, including one this build cannot type:
/// `apply_remote` turns away only something that is not an envelope at all, or
/// carries no `seq`, and either is a fixture bug.
#[test]
fn logs_every_row() {
    for fixture in load_fixtures() {
        let (_, count) = applied(&fixture, &fixture.events);
        assert_eq!(
            count,
            fixture.events.len(),
            "{}: a row the gate rejects is a fixture bug, not a case",
            fixture.name
        );
    }
}

#[test]
fn reads_match_expected_json() {
    for fixture in load_fixtures() {
        let expected: Value = serde_json::from_str(
            &fs::read_to_string(fixture.dir.join("expected.json"))
                .unwrap_or_else(|_| panic!("{}/expected.json is missing", fixture.name)),
        )
        .expect("expected.json parses");
        let (core, _) = applied(&fixture, &fixture.events);
        let reads = probe(&core, &fixture.events);
        assert_same(
            &reads,
            &expected,
            &format!("{}: reads vs expected.json", fixture.name),
        );
    }
}

#[test]
fn reads_the_same_after_applying_the_log_twice() {
    for fixture in load_fixtures() {
        let (core, _) = applied(&fixture, &fixture.events);
        let once = probe(&core, &fixture.events);
        core.apply_remote(&fixture.events).expect("second apply");
        assert_same(
            &probe(&core, &fixture.events),
            &once,
            &format!("{}: idempotence", fixture.name),
        );
    }
}

#[test]
fn reads_the_same_from_a_fresh_core_that_imported_the_export() {
    for fixture in load_fixtures() {
        let (core, _) = applied(&fixture, &fixture.events);
        let restored = fresh(&fixture);
        restored
            .import_data(&core.export_data().expect("export"))
            .expect("import");
        assert_same(
            &data_only(probe(&restored, &fixture.events)),
            &data_only(probe(&core, &fixture.events)),
            &format!("{}: export/import round trip", fixture.name),
        );
    }
}

#[test]
fn exports_the_log_it_was_given_field_for_field() {
    for fixture in load_fixtures() {
        let (core, _) = applied(&fixture, &fixture.events);
        let exported: Value =
            serde_json::from_str(&core.export_data().expect("export")).expect("export parses");
        let mut seen = BTreeSet::new();
        let mut input: Vec<Value> = fixture
            .events
            .iter()
            .filter(|e| seen.insert(e["id"].as_str().unwrap_or("").to_owned()))
            .cloned()
            .collect();
        input.sort_by(|a, b| {
            a["seq"]
                .as_f64()
                .unwrap_or(0.0)
                .partial_cmp(&b["seq"].as_f64().unwrap_or(0.0))
                .expect("seqs are numbers")
        });
        for event in &mut input {
            event
                .as_object_mut()
                .expect("event is an object")
                .remove("seq");
        }
        assert_same(
            &canonical(exported["events"].clone()),
            &canonical(Value::Array(input)),
            &format!("{}: exported log vs input", fixture.name),
        );
    }
}

#[test]
fn reads_the_same_in_reverse_arrival_order_where_order_free() {
    for fixture in load_fixtures().into_iter().filter(|f| f.meta.order_free) {
        let (forwards, _) = applied(&fixture, &fixture.events);
        let reversed: Vec<Value> = fixture.events.iter().rev().cloned().collect();
        let (backwards, _) = applied(&fixture, &reversed);
        assert_same(
            &probe(&backwards, &fixture.events),
            &probe(&forwards, &fixture.events),
            &format!("{}: reverse arrival order", fixture.name),
        );
    }
}
