//! What the native host adds: a file that outlives the process. Applies a
//! fixture's log, reopens the same file and reads the same answers. `cards` is
//! compared across the reopen only, since this host's clock is not the
//! fixture's.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use sapling_db::Core;
use sapling_store::{CoreHandle, DATABASE_FILE, DEVICE_ID_FILE};

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src/lib/db/fixtures/broad")
}

fn read_json(path: PathBuf) -> Value {
    serde_json::from_str(&fs::read_to_string(&path).expect("fixture file")).expect("fixture parses")
}

/// One call on the core thread, its answer as JSON — panics on the errors a
/// fixture cannot produce.
fn on<T: serde::Serialize>(
    core: &CoreHandle,
    what: &'static str,
    call: impl FnOnce(&Core) -> sapling_db::Result<T> + Send + 'static,
) -> Value {
    let answer = core
        .run(move |core| call(core).map(|answer| serde_json::to_value(answer)))
        .unwrap_or_else(|error| panic!("{what}: {error}"))
        .unwrap_or_else(|error| panic!("{what}: {}", error.0))
        .unwrap_or_else(|error| panic!("{what}: {error}"));
    integral(answer)
}

/// `value` with every whole-valued number as an integer: `expected.json` was
/// written by JavaScript.
fn integral(value: Value) -> Value {
    match value {
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < 9e15 => Value::from(f as i64),
            _ => Value::Number(n),
        },
        Value::Array(items) => Value::Array(items.into_iter().map(integral).collect()),
        Value::Object(entries) => Value::Object(
            entries
                .into_iter()
                .map(|(key, item)| (key, integral(item)))
                .collect(),
        ),
        other => other,
    }
}

/// `getAllItems`, sorted by id — the shape `expected.json` records.
fn all_items(core: &CoreHandle) -> Value {
    let mut rows = on(core, "getAllItems", move |core| core.get_all_items())
        .as_array()
        .expect("getAllItems is an array")
        .clone();
    rows.sort_by(|a, b| {
        a["id"]
            .as_str()
            .unwrap_or("")
            .cmp(b["id"].as_str().unwrap_or(""))
    });
    Value::Array(rows)
}

/// Items without their clock-dependent `cards`.
fn without_derived(mut items: Value) -> Value {
    for row in items.as_array_mut().expect("an array of items") {
        row.as_object_mut().expect("an item").remove("cards");
    }
    items
}

/// Every item's `(id, cards)` — what the module note says is checked instead
/// of a blessed value.
fn derived(items: &Value) -> Vec<(String, Value)> {
    items
        .as_array()
        .expect("an array of items")
        .iter()
        .map(|row| {
            let cards = row["cards"].clone();
            assert!(cards.is_object(), "every item read carries its cards");
            (row["id"].as_str().unwrap_or_default().to_owned(), cards)
        })
        .collect()
}

#[test]
fn the_database_outlives_the_process() {
    let expected = read_json(fixture_dir().join("expected.json"));
    let expected_items = without_derived(expected["getAllItems"].clone());
    let events = read_json(fixture_dir().join("events.json"))["events"].clone();
    let count = events.as_array().expect("events is an array").len();

    let dir = std::env::temp_dir().join(format!(
        "sapling-desktop-persistence-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = fs::remove_dir_all(&dir);

    // First run: a directory that does not exist yet, and a log arriving off sync.
    let core = CoreHandle::open(&dir).expect("the core opens on a fresh directory");
    let log = events.as_array().expect("events is an array").clone();
    let applied = on(&core, "applyRemote", move |core| core.apply_remote(&log));
    assert_eq!(applied, json!(count), "every fixture row applies");
    let first = all_items(&core);
    assert_eq!(
        without_derived(first.clone()),
        expected_items,
        "getAllItems, first run"
    );
    assert_eq!(
        on(&core, "getProfile", Core::get_profile),
        expected["getProfile"],
        "getProfile, first run"
    );

    let device_id = fs::read_to_string(dir.join(DEVICE_ID_FILE)).expect("the device id is written");
    assert!(!device_id.trim().is_empty(), "the device id is not blank");
    assert!(
        dir.join(DATABASE_FILE).is_file(),
        "the database is a file on disk"
    );

    // Closing: dropping the handle joins the thread, so the connection is gone.
    drop(core);

    // Second run: the same directory, nothing re-applied.
    let core = CoreHandle::open(&dir).expect("the core reopens on the same file");
    let second = all_items(&core);
    assert_eq!(
        without_derived(second.clone()),
        expected_items,
        "getAllItems, after reopening"
    );
    assert_eq!(
        derived(&second),
        derived(&first),
        "the derived schedule survives the process, and is read off the same cards"
    );
    assert_eq!(
        on(&core, "getProfile", Core::get_profile),
        expected["getProfile"],
        "getProfile, after reopening"
    );
    assert_eq!(
        fs::read_to_string(dir.join(DEVICE_ID_FILE)).expect("the device id is still there"),
        device_id,
        "the device id is minted once and kept — it is half of a review's identity"
    );

    drop(core);
    let _ = fs::remove_dir_all(&dir);
}

/// Concurrent callers are serialised: one thread owns the core, so every write
/// lands, and a read issued after a write sees it. Which of two concurrent
/// calls wins is the pool's.
#[test]
fn concurrent_calls_are_serialised_and_none_is_lost() {
    use std::sync::Arc;

    fn shareable<T: Send + Sync + 'static>() {}
    shareable::<CoreHandle>();
    shareable::<sapling_store::Database>();

    let dir = std::env::temp_dir().join(format!(
        "sapling-desktop-concurrent-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = fs::remove_dir_all(&dir);

    let core = Arc::new(CoreHandle::open(&dir).expect("the core opens on a fresh directory"));
    let terms: Vec<String> = (0..16).map(|n| format!("word-{n}")).collect();

    let writers: Vec<_> = terms
        .iter()
        .map(|term| {
            let core = Arc::clone(&core);
            let term = term.clone();
            std::thread::spawn(move || {
                on(&core, "markWord", move |core| core.mark_word(&term, true));
            })
        })
        .collect();
    for writer in writers {
        writer.join().expect("a writer finishes");
    }

    let mut known: Vec<String> = on(&core, "getKnownTerms", Core::get_known_terms)
        .as_array()
        .expect("an array of terms")
        .iter()
        .map(|term| term.as_str().unwrap_or_default().to_owned())
        .collect();
    known.sort();
    let mut expected = terms.clone();
    expected.sort();
    assert_eq!(
        known, expected,
        "every concurrent write landed exactly once"
    );

    // Back to back on one thread: the sequential guarantee the window's queue
    // restores on top of the pool.
    on(&core, "markWord", |core| {
        core.mark_word("written-then-read", true)
    });
    let after = on(&core, "getKnownTerms", Core::get_known_terms);
    assert!(
        after
            .as_array()
            .expect("an array of terms")
            .iter()
            .any(|term| term == "written-then-read"),
        "a read issued after a write sees it"
    );

    drop(core);
    let _ = fs::remove_dir_all(&dir);
}

/// A file that will not open is a message, not a crash.
#[test]
fn a_database_that_will_not_open_answers_why() {
    use sapling_store::Database;

    // A data directory *under a regular file* cannot be created on any OS.
    let file = std::env::temp_dir().join(format!(
        "sapling-desktop-not-a-directory-{}",
        std::process::id()
    ));
    fs::write(&file, b"").expect("the blocking file is written");
    let dir = file.join("data");

    let db = Database::open(&dir);
    let error = db.error().expect("the open failed").to_owned();
    assert!(
        error.starts_with("The database could not be opened: "),
        "the message is readable as-is: {error}"
    );
    assert_eq!(
        db.core().err(),
        Some(error),
        "asking for the core answers the reason, so every call does"
    );

    let _ = fs::remove_file(&file);
}
