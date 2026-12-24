//! The Writing deck: candidates from stable words, what a `build` card asks,
//! stroke writing only when asked for, character cards folded in any arrival
//! order, and none of them reaching a word's cards.

use std::cell::Cell;
use std::rc::Rc;

use sapling_db::writing::WritingPractice;
use sapling_db::Core;
use sapling_domain::cards::Template;
use sapling_domain::Utc;
use sapling_store::rusqlite_sql::RusqliteSql;
use serde_json::{json, Value};

const T0: f64 = 1_710_000_000_000.0;
const DAY: f64 = 86_400_000.0;

fn open(clock: Rc<Cell<f64>>) -> Core {
    let next = Cell::new(0);
    Core::open(
        Box::new(RusqliteSql::in_memory().expect("in-memory sqlite")),
        "dev-test",
        move || clock.get(),
        move || {
            next.set(next.get() + 1);
            format!("local-{}", next.get())
        },
        Utc,
    )
    .expect("schema applies")
}

fn row(seq: u32, id: &str, kind: &str, at: f64, payload: Value) -> Value {
    json!({ "seq": seq, "id": id, "type": kind, "at": at, "device": "devA", "payload": payload })
}

/// A word, and a review whose grade sets how stable it is: Easy lands a new
/// card past a week, Good well short of one.
fn word(seq: u32, id: &str, term: &str, grade: u8) -> Vec<Value> {
    vec![
        row(
            seq,
            &format!("add-{id}"),
            "itemAdded",
            T0,
            json!({ "id": id, "kind": "vocab", "term": term, "meaning": format!("meaning of {term}"), "introducedAt": T0 }),
        ),
        row(
            seq + 1,
            &format!("rev-{id}"),
            "itemReviewed",
            T0 + 1000.0,
            json!({ "device": "devA", "at": T0 + 1000.0, "itemId": id, "grade": grade }),
        ),
    ]
}

fn practice(character: &str, level: u8, mistakes: u32, hinted: bool) -> WritingPractice {
    WritingPractice {
        template: Template::Write,
        character: character.into(),
        level,
        mistakes,
        hinted,
        item_id: "w1".into(),
        word: "学生".into(),
        duration_ms: 3000.0,
    }
}

/// Stroke writing on, building off: the deck as it was before `build`.
fn strokes_only(core: &Core) {
    let settings = serde_json::from_value(json!({
        "templates": { "build": { "entry": "off", "retention": 0.9 } },
        "decks": { "writing": { "newPerDay": 5, "strokes": true } }
    }))
    .unwrap();
    core.set_review_settings(&settings).unwrap();
}

fn session(core: &Core) -> Vec<(String, bool, String)> {
    core.writing_session(None)
        .unwrap()
        .into_iter()
        .map(|card| (card.character, card.is_new, card.prompt.word))
        .collect()
}

#[test]
fn new_characters_come_from_stable_words_strongest_first() {
    let core = open(Rc::new(Cell::new(T0 + DAY)));
    strokes_only(&core);
    let mut log = Vec::new();
    log.extend(word(1, "w1", "学生", 4));
    log.extend(word(3, "w2", "中文", 3));
    log.extend(word(5, "w3", "学校", 4));
    log.push(row(
        7,
        "del-w3",
        "itemDeleted",
        T0 + 2000.0,
        json!({ "itemId": "w3" }),
    ));
    core.apply_remote(&log).unwrap();

    // 中文 is not a week stable and 学校 is deleted.
    assert_eq!(
        session(&core),
        vec![
            ("学".into(), true, "学生".into()),
            ("生".into(), true, "学生".into()),
        ]
    );
    assert_eq!(core.writing_session(Some(1)).unwrap().len(), 1, "the limit");
}

#[test]
fn a_shared_character_is_offered_once_from_its_strongest_word() {
    let core = open(Rc::new(Cell::new(T0 + DAY)));
    strokes_only(&core);
    let mut log = word(1, "w1", "学生", 4);
    log.extend(word(3, "w2", "学习", 4));
    // A second Easy makes 学习 the stronger word.
    log.push(row(
        5,
        "rev-w2-again",
        "itemReviewed",
        T0 + 10.0 * DAY,
        json!({ "device": "devA", "at": T0 + 10.0 * DAY, "itemId": "w2", "grade": 4 }),
    ));
    core.apply_remote(&log).unwrap();
    assert_eq!(
        session(&core),
        vec![
            ("学".into(), true, "学习".into()),
            ("习".into(), true, "学习".into()),
            ("生".into(), true, "学生".into()),
        ]
    );
}

/// Every `write` card: its character, ladder level and reviews.
fn written(core: &Core) -> Vec<(String, f64, f64)> {
    core.query("SELECT * FROM cards WHERE template = 'write'", &[])
        .unwrap()
        .iter()
        .map(|card| {
            (
                card.text("subject").unwrap().to_owned(),
                card.f64("level").unwrap(),
                card.f64("reviews").unwrap(),
            )
        })
        .collect()
}

#[test]
fn practice_never_touches_a_word() {
    let clock = Rc::new(Cell::new(T0 + DAY));
    let core = open(clock.clone());
    strokes_only(&core);
    core.apply_remote(&word(1, "w1", "学生", 4)).unwrap();
    let before = core.get_item("w1").unwrap();
    let reviews = |core: &Core| {
        core.query("SELECT * FROM cardReviews WHERE template <> 'write'", &[])
            .unwrap()
            .len()
    };
    let count = reviews(&core);

    core.record_writing(&practice("学", 0, 0, false)).unwrap();
    assert_eq!(written(&core), [("学".into(), 1.0, 1.0)]);
    assert_eq!(core.get_item("w1").unwrap(), before);
    assert_eq!(reviews(&core), count);
    for table in ["results", "challenges", "difficultyParts"] {
        assert!(
            core.query(&format!("SELECT * FROM {table}"), &[])
                .unwrap()
                .is_empty(),
            "{table}"
        );
    }

    // Practised, so no longer new, and not due yet.
    assert_eq!(session(&core), vec![("生".into(), true, "学生".into())]);
    // Due later, asked first and inside its strongest word.
    clock.set(T0 + 30.0 * DAY);
    assert_eq!(
        session(&core),
        vec![
            ("学".into(), false, "学生".into()),
            ("生".into(), true, "学生".into()),
        ]
    );
}

#[test]
fn an_invalid_practice_is_refused() {
    let core = open(Rc::new(Cell::new(T0)));
    assert!(core.record_writing(&practice("学生", 0, 0, false)).is_err());
    assert!(core.record_writing(&practice("学", 4, 0, false)).is_err());
    assert!(written(&core).is_empty());
}

#[test]
fn the_fold_is_the_same_in_either_arrival_order() {
    let practices = [
        ("p1", T0, 0, 0, false),
        ("p2", T0 + DAY, 1, 0, false),
        ("p3", T0 + 3.0 * DAY, 2, 5, false),
        ("p4", T0 + 6.0 * DAY, 1, 0, false),
    ];
    let rows: Vec<Value> = practices
        .iter()
        .enumerate()
        .map(|(i, (id, at, level, mistakes, hinted))| {
            row(
                i as u32 + 1,
                id,
                "characterPracticed",
                *at,
                json!({ "character": "学", "level": level, "mistakes": mistakes, "hinted": hinted, "itemId": "w1", "word": "学生" }),
            )
        })
        .collect();
    let forward = open(Rc::new(Cell::new(T0 + 7.0 * DAY)));
    forward.apply_remote(&rows).unwrap();
    let backward = open(Rc::new(Cell::new(T0 + 7.0 * DAY)));
    let reversed: Vec<Value> = rows.iter().rev().cloned().collect();
    backward.apply_remote(&reversed).unwrap();

    let cards = "SELECT * FROM cards";
    assert_eq!(
        forward.query(cards, &[]).unwrap(),
        backward.query(cards, &[]).unwrap()
    );
    // The newest practice — a clean pass at level 1 — sets the level; the
    // legacy practices fold as `write` reviews, not legacy ones.
    assert_eq!(written(&forward), [("学".into(), 2.0, 4.0)]);
}

#[test]
fn a_new_card_review_and_a_legacy_practice_fold_into_one_write_card() {
    let clock = Rc::new(Cell::new(T0 + DAY));
    let core = open(clock.clone());
    core.apply_remote(&[row(
        1,
        "p1",
        "characterPracticed",
        T0,
        json!({ "character": "学", "level": 2, "mistakes": 0, "hinted": false, "itemId": "w1", "word": "学生" }),
    )])
    .unwrap();
    core.record_writing(&practice("学", 3, 0, false)).unwrap();
    assert_eq!(written(&core), [("学".into(), 3.0, 2.0)]);
    let legacy: Vec<f64> = core
        .query("SELECT legacy FROM cardReviews ORDER BY at", &[])
        .unwrap()
        .iter()
        .map(|r| r.f64("legacy").unwrap())
        .collect();
    assert_eq!(legacy, [0.0, 0.0]);
}

fn build(character: &str, level: u8, mistakes: u32) -> WritingPractice {
    WritingPractice {
        template: Template::Build,
        ..practice(character, level, mistakes, false)
    }
}

#[test]
fn the_deck_builds_characters_and_passes_over_simple_shapes() {
    let core = open(Rc::new(Cell::new(T0 + DAY)));
    let mut log = word(1, "w1", "请", 4);
    log.extend(word(3, "w2", "人", 4));
    log.extend(word(5, "w3", "清", 4));
    core.apply_remote(&log).unwrap();
    let cards = core.writing_session(None).unwrap();
    assert_eq!(
        cards.iter().map(|c| &*c.character).collect::<Vec<_>>(),
        ["请", "清"],
        "人 has no parts"
    );

    let qing = cards[0].build.as_ref().unwrap();
    assert_eq!(qing.layout, "⿰讠青");
    let given: Vec<bool> = qing.parts.iter().map(|p| p.given).collect();
    assert_eq!(given, [false, true], "the meaning part is asked first");
    assert_eq!(qing.tiles.len(), 4);
    assert!(qing.tiles.iter().any(|t| t.part == "讠"));
    assert!(qing.tiles.iter().all(|t| t.part != "青"));
    assert_eq!(qing.strokes.len(), 10);
    assert_eq!(
        (&*qing.kin[0].character, &*qing.kin[0].part),
        ("清", "青"),
        "the sound part's kin"
    );
}

#[test]
fn building_climbs_to_every_part_and_no_layout() {
    let clock = Rc::new(Cell::new(T0 + DAY));
    let core = open(clock.clone());
    core.apply_remote(&word(1, "w1", "请", 4)).unwrap();
    for (level, tiles) in [(0, 4), (1, 6), (2, 8), (3, 8)] {
        let cards = core.writing_session(None).unwrap();
        let asked = cards[0].build.as_ref().unwrap();
        assert_eq!((cards[0].level, asked.tiles.len()), (level, tiles));
        assert_eq!(asked.parts.iter().any(|p| p.given), level == 0);
        assert_eq!(asked.show_layout, level < 3);
        assert_eq!(asked.tiles[0].meaning.is_some(), level < 2);
        core.record_writing(&build("请", level, 0)).unwrap();
        clock.set(clock.get() + 200.0 * DAY);
    }
}

#[test]
fn strokes_and_building_are_separate_histories_and_never_the_same_day() {
    let clock = Rc::new(Cell::new(T0 + DAY));
    let core = open(clock.clone());
    core.apply_remote(&word(1, "w1", "请", 4)).unwrap();
    core.record_writing(&WritingPractice {
        template: Template::Write,
        ..practice("请", 3, 0, false)
    })
    .unwrap();
    clock.set(T0 + 60.0 * DAY);
    let kinds = |core: &Core| -> Vec<(bool, bool)> {
        core.writing_session(None)
            .unwrap()
            .iter()
            .map(|c| (c.build.is_some(), c.is_new))
            .collect()
    };
    assert_eq!(kinds(&core), [(true, true)], "the old card is not served");

    let on = serde_json::from_value(json!({
        "decks": { "writing": { "newPerDay": 5, "strokes": true } }
    }))
    .unwrap();
    core.set_review_settings(&on).unwrap();
    assert_eq!(kinds(&core), [(false, false)], "one card per character");
    core.record_writing(&practice("请", 3, 0, false)).unwrap();
    assert_eq!(kinds(&core), [], "building waits for tomorrow");
    clock.set(T0 + 61.0 * DAY);
    assert_eq!(kinds(&core), [(true, true)]);
}

#[test]
fn a_word_card_cannot_be_filed_as_writing() {
    let core = open(Rc::new(Cell::new(T0)));
    let practice = WritingPractice {
        template: Template::Read,
        ..practice("学", 0, 0, false)
    };
    assert!(core.record_writing(&practice).is_err());
}
