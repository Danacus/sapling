//! Character writing: candidates from the stable words, the ladder folded per
//! character in `(at, event id)` order whatever the arrival order, and no
//! write ever reaching a word.

use std::cell::Cell;
use std::rc::Rc;

use sapling_db::Core;
use sapling_domain::events::CharacterPracticed;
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

fn practice(character: &str, level: u8, mistakes: u32, hinted: bool) -> CharacterPracticed {
    CharacterPracticed {
        character: character.into(),
        level,
        mistakes,
        hinted,
        item_id: "w1".into(),
        word: "学生".into(),
    }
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

#[test]
fn practice_never_touches_a_word() {
    let clock = Rc::new(Cell::new(T0 + DAY));
    let core = open(clock.clone());
    core.apply_remote(&word(1, "w1", "学生", 4)).unwrap();
    let before = core.get_item("w1").unwrap();
    let reviews = |core: &Core| core.query("SELECT * FROM reviews", &[]).unwrap().len();
    let count = reviews(&core);

    let folded = core
        .record_character_practice(&practice("学", 0, 0, false))
        .unwrap();
    assert_eq!((folded.level, folded.review_count), (1, 1.0));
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
    assert!(core
        .record_character_practice(&practice("学生", 0, 0, false))
        .is_err());
    assert!(core
        .record_character_practice(&practice("学", 4, 0, false))
        .is_err());
    assert!(core.get_characters().unwrap().is_empty());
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

    let read = forward.get_characters().unwrap();
    assert_eq!(read, backward.get_characters().unwrap());
    // The newest practice — a clean pass at level 1 — sets the level.
    assert_eq!((read[0].level, read[0].review_count), (2, 4.0));
}
