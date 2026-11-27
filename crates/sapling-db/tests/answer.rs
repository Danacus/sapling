//! `recordAnswer` files an answered challenge in one transaction: the result
//! and the serve stamp, and never a review — practice reads card memory and
//! does not write it (`docs/cards.md`).

use std::cell::Cell;
use std::rc::Rc;

use sapling_db::Core;
use sapling_domain::events::{ItemAdded, Payload};
use sapling_domain::types::{ChallengeResult, ItemKind, Verdict};
use sapling_domain::Utc;
use sapling_store::rusqlite_sql::RusqliteSql;
use serde_json::{json, Value};

const NOW: f64 = 1_710_000_000_000.0;
const ANSWERED: f64 = NOW + 5_000.0;

fn core() -> Core {
    let next = Rc::new(Cell::new(0));
    Core::open(
        Box::new(RusqliteSql::in_memory().expect("in-memory sqlite")),
        "dev-test",
        || NOW,
        move || {
            next.set(next.get() + 1);
            format!("e{}", next.get())
        },
        Utc,
    )
    .expect("schema applies")
}

/// Two words and a pooled passage about both.
fn seeded() -> Core {
    let core = core();
    for (id, term) in [("i1", "yo"), ("i2", "bebo")] {
        core.commit(Payload::ItemAdded(ItemAdded {
            id: id.to_owned(),
            kind: ItemKind::Vocab,
            term: term.to_owned(),
            meaning: term.to_owned(),
            romanization: None,
            notes: None,
            introduced_at: NOW,
        }))
        .expect("item");
    }
    let challenge = json!({ "id": "c1", "type": "multi-cloze", "direction": "toTarget",
        "passage": "___1___ ___2___ café.",
        "gaps": [{ "itemId": "i1", "acceptedAnswers": ["Yo"] }, { "itemId": "i2", "acceptedAnswers": ["bebo"] }],
        "wordBank": ["Yo", "bebo", "como", "leo"], "itemIds": ["i1", "i2"] });
    core.add_to_pool(&[challenge], Some(NOW), None)
        .expect("pool");
    core
}

fn result(challenge: &str, verdict: Verdict) -> ChallengeResult {
    ChallengeResult {
        challenge_id: challenge.to_owned(),
        verdict,
        answer_given: "1: Yo · 2: como".to_owned(),
        at: ANSWERED,
        shown: Some("answers".to_owned()),
    }
}

/// The log after the seed, as `(type, payload)` — ids and envelope times are
/// minted per call and are not the format.
fn written(core: &Core, skip: usize) -> Vec<(String, Value)> {
    let export: Value = serde_json::from_str(&core.export_data().expect("export")).expect("json");
    export["events"]
        .as_array()
        .expect("rows")
        .iter()
        .skip(skip)
        .map(|event| {
            let kind = event["type"].as_str().expect("type").to_owned();
            (kind, event["payload"].clone())
        })
        .collect()
}

const SEED_EVENTS: usize = 3;

#[test]
fn an_answer_files_its_result_and_stamp_and_no_review() {
    let core = seeded();
    let before = core.get_item("i1").unwrap().unwrap().cards;
    core.record_answer(&result("c1", Verdict::Wrong))
        .expect("filed");
    let kinds: Vec<String> = written(&core, SEED_EVENTS)
        .into_iter()
        .map(|(kind, _)| kind)
        .collect();
    assert_eq!(kinds, ["resultLogged", "challengeServed"]);
    assert_eq!(core.get_item("i1").unwrap().unwrap().cards, before);
    assert_eq!(core.recent_results(5).unwrap().len(), 1);
}

#[test]
fn an_unpooled_round_is_logged_without_a_stamp() {
    let core = seeded();
    core.record_answer(&result("round-2", Verdict::Correct))
        .expect("filed");
    let kinds: Vec<String> = written(&core, SEED_EVENTS)
        .into_iter()
        .map(|(kind, _)| kind)
        .collect();
    assert_eq!(kinds, ["resultLogged"]);
}
