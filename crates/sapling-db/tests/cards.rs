//! Cards (`docs/cards.md`): folds, undos, statuses and settings in any arrival
//! order, and the Words deck's queue with its limits.

use std::cell::Cell;
use std::rc::Rc;

use sapling_db::cards::QueueKind;
use sapling_db::{Core, Param};
use sapling_domain::cards::{
    CardStatus, DeckSettings, EntrySetting, Face, ReviewOrder, ReviewSettings, Template,
    TemplateSettings,
};
use sapling_domain::types::KnowledgeItem;
use sapling_domain::Utc;
use sapling_store::rusqlite_sql::RusqliteSql;
use serde_json::{json, Value};

const T0: f64 = 1_710_000_000_000.0;
const DAY: f64 = 86_400_000.0;

fn open(clock: Rc<Cell<f64>>) -> Core {
    let next = Cell::new(0);
    Core::open(
        Box::new(RusqliteSql::in_memory().expect("in-memory sqlite")),
        "devA",
        move || clock.get(),
        move || {
            next.set(next.get() + 1);
            format!("local-{:04}", next.get())
        },
        Utc,
    )
    .expect("schema applies")
}

fn row(seq: u32, id: &str, kind: &str, at: f64, device: &str, payload: Value) -> Value {
    json!({ "seq": seq, "id": id, "type": kind, "at": at, "device": device, "payload": payload })
}

fn added(seq: u32, id: &str, term: &str) -> Value {
    row(
        seq,
        &format!("add-{id}"),
        "itemAdded",
        T0,
        "devA",
        json!({ "id": id, "kind": "vocab", "term": term, "meaning": format!("m {term}"), "introducedAt": T0 + f64::from(seq) }),
    )
}

fn reviewed(seq: u32, id: &str, card: &str, at: f64, grade: u8) -> Value {
    row(
        seq,
        id,
        "cardReviewed",
        at,
        "devB",
        json!({ "card": card, "grade": grade, "durationMs": 4000 }),
    )
}

fn item(core: &Core, id: &str) -> KnowledgeItem {
    core.get_item(id).unwrap().expect("the word is there")
}

fn read_of(core: &Core, id: &str) -> Value {
    serde_json::to_value(&item(core, id).cards.unwrap().read).unwrap()
}

#[test]
fn a_card_folds_the_same_in_every_arrival_order_and_an_undo_lands_either_side() {
    let log = vec![
        added(1, "w", "gato"),
        reviewed(2, "r1", "read:w", T0 + 1000.0, 3),
        reviewed(3, "r2", "read:w", T0 + DAY, 1),
        reviewed(4, "r3", "read:w", T0 + 3.0 * DAY, 3),
        row(
            5,
            "u1",
            "cardReviewUndone",
            T0 + DAY + 5.0,
            "devB",
            json!({ "reviewId": "r2" }),
        ),
    ];
    let clock = Rc::new(Cell::new(T0 + 4.0 * DAY));
    let forward = open(clock.clone());
    forward.apply_remote(&log).unwrap();
    let backward = open(clock.clone());
    let reversed: Vec<Value> = log.iter().rev().cloned().collect();
    backward.apply_remote(&reversed).unwrap();
    assert_eq!(read_of(&forward, "w"), read_of(&backward, "w"));
    assert_eq!(read_of(&forward, "w")["reviews"], json!(2.0));

    // Without the undone review at all, the card is the same.
    let never = open(clock);
    let without: Vec<Value> = log
        .iter()
        .filter(|e| e["id"] != "r2" && e["id"] != "u1")
        .cloned()
        .collect();
    never.apply_remote(&without).unwrap();
    assert_eq!(read_of(&never, "w"), read_of(&forward, "w"));
}

#[test]
fn legacy_reviews_fold_as_read_and_an_amendment_replaces_the_one_it_names() {
    let clock = Rc::new(Cell::new(T0 + 2.0 * DAY));
    let legacy = open(clock.clone());
    legacy
        .apply_remote(&[
            added(1, "w", "gato"),
            row(
                2,
                "e2",
                "itemReviewed",
                T0 + 1000.0,
                "devA",
                json!({ "device": "devA", "at": T0 + 1000.0, "itemId": "w", "grade": 1 }),
            ),
            row(
                3,
                "e3",
                "reviewAmended",
                T0 + 2000.0,
                "devA",
                json!({ "device": "devA", "at": T0 + 1000.0, "itemId": "w", "grade": 3, "replaces": T0 + 1000.0 }),
            ),
        ])
        .unwrap();
    let new = open(clock);
    new.apply_remote(&[
        added(1, "w", "gato"),
        reviewed(2, "r", "read:w", T0 + 1000.0, 3),
    ])
    .unwrap();
    assert_eq!(read_of(&legacy, "w"), read_of(&new, "w"));
    let flags: Vec<f64> = legacy
        .query("SELECT legacy FROM cardReviews", &[])
        .unwrap()
        .iter()
        .map(|r| r.f64("legacy").unwrap())
        .collect();
    assert_eq!(flags, [1.0], "parameter fitting skips it");
}

#[test]
fn a_status_is_last_writer_wins_and_entry_is_derived() {
    let clock = Rc::new(Cell::new(T0 + DAY));
    let status = |seq: u32, id: &str, at: f64, value: &str| {
        row(
            seq,
            id,
            "cardStatusSet",
            at,
            "devA",
            json!({ "card": "recall:w", "status": value }),
        )
    };
    let log = vec![
        added(1, "w", "gato"),
        status(2, "s1", T0 + 10.0, "active"),
        status(3, "s2", T0 + 20.0, "suspended"),
    ];
    for order in [log.clone(), log.iter().rev().cloned().collect()] {
        let core = open(clock.clone());
        core.apply_remote(&order).unwrap();
        let cards = item(&core, "w").cards.unwrap();
        let recall = cards.recall.unwrap();
        assert_eq!(recall.status, CardStatus::Suspended);
        assert!(!recall.entered);
        assert!(cards.read.unwrap().entered, "read enters on adding");
        assert!(
            !cards.listen.unwrap().entered,
            "listen waits for read stability"
        );
    }

    // A Good first review leaves read short of three days; an Easy one lands
    // it past a week, and both rules hold.
    for (grade, entered) in [(3, false), (4, true)] {
        let core = open(clock.clone());
        core.apply_remote(&[added(1, "w", "gato"), reviewed(2, "r", "read:w", T0, grade)])
            .unwrap();
        let cards = item(&core, "w").cards.unwrap();
        assert_eq!(cards.listen.unwrap().entered, entered);
        assert_eq!(cards.recall.unwrap().entered, entered);
    }
}

#[test]
fn a_retention_change_refolds_and_entry_off_closes_a_template() {
    let clock = Rc::new(Cell::new(T0 + 30.0 * DAY));
    let core = open(clock.clone());
    core.apply_remote(&[
        added(1, "w", "gato"),
        reviewed(2, "r1", "read:w", T0, 3),
        reviewed(3, "r2", "read:w", T0 + 600_000.0, 3),
        reviewed(4, "r3", "read:w", T0 + 5.0 * DAY, 3),
    ])
    .unwrap();
    let before = read_of(&core, "w");
    let mut settings = core.get_review_settings().unwrap();
    settings.templates.read = Some(TemplateSettings {
        entry: EntrySetting::Days(0.0),
        retention: 0.8,
    });
    settings.templates.listen = Some(TemplateSettings {
        entry: serde_json::from_value(json!("off")).unwrap(),
        retention: 0.9,
    });
    core.set_review_settings(&settings).unwrap();
    let after = read_of(&core, "w");
    assert_eq!(before["stability"], after["stability"]);
    assert!(after["due"].as_f64() > before["due"].as_f64());
    let cards = item(&core, "w").cards.unwrap();
    assert!(!cards.listen.unwrap().entered, "off enters nothing");
    assert!(core
        .set_review_settings(&ReviewSettings {
            templates: serde_json::from_value(json!({ "read": { "entry": 0, "retention": 2 } }))
                .unwrap(),
            ..ReviewSettings::default()
        })
        .is_err());
}

#[test]
fn a_deleted_word_takes_its_cards_and_a_write_card_survives_it() {
    let clock = Rc::new(Cell::new(T0 + DAY));
    let core = open(clock);
    core.apply_remote(&[
        added(1, "w", "学生"),
        reviewed(2, "r1", "read:w", T0, 4),
        row(
            3,
            "p1",
            "characterPracticed",
            T0 + 10.0,
            "devA",
            json!({ "character": "学", "level": 0, "mistakes": 0, "hinted": false, "itemId": "w", "word": "学生" }),
        ),
        row(
            4,
            "del",
            "itemDeleted",
            T0 + 20.0,
            "devA",
            json!({ "itemId": "w" }),
        ),
        reviewed(5, "r2", "read:w", T0 + 30.0, 3),
    ])
    .unwrap();
    let left: Vec<String> = core
        .query("SELECT card FROM cardReviews", &[])
        .unwrap()
        .iter()
        .map(|r| r.text("card").unwrap().to_owned())
        .collect();
    assert_eq!(left, ["write:学"]);
    let folded = core
        .query("SELECT id FROM cards WHERE id = 'write:学'", &[])
        .unwrap();
    assert_eq!(folded.len(), 1);
}

#[test]
fn the_words_deck_buries_siblings_and_keeps_its_new_limit() {
    let clock = Rc::new(Cell::new(T0 + 10.0 * DAY));
    let core = open(clock.clone());
    let mut log: Vec<Value> = (0..25)
        .map(|i| added(i + 1, &format!("w{i:02}"), &format!("t{i}")))
        .collect();
    // w00 is a week stable on read, so recall and listen have entered.
    log.push(reviewed(40, "r1", "read:w00", T0, 4));
    log.push(reviewed(41, "r2", "read:w00", T0 + 4.0 * DAY, 4));
    core.apply_remote(&log).unwrap();

    let queue = core.review_queue().unwrap();
    assert_eq!(queue.new, 20.0, "the daily new limit");
    assert_eq!(queue.cards[0].queue, QueueKind::New);
    assert_eq!(queue.cards[0].template, Template::Read);
    assert_eq!(queue.cards[0].intervals.len(), 4);

    // Reviewing one of w00's cards today buries its others.
    let filed = core.review_card("recall:w00", 3.0, 70_000.0).unwrap();
    let queue = core.review_queue().unwrap();
    assert!(queue
        .cards
        .iter()
        .all(|c| c.card != "listen:w00" && c.card != "read:w00"));
    assert_eq!(
        queue.new, 19.0,
        "a first review today counts against the limit"
    );
    let duration: f64 = core
        .query(
            "SELECT durationMs FROM cardReviews WHERE id = ?",
            &[Param::text(&filed.review_id)],
        )
        .unwrap()[0]
        .f64("durationMs")
        .unwrap();
    assert_eq!(duration, 60_000.0, "capped at a minute");

    // Undone, the card is new again and the day's new count is back.
    core.undo_card_review(&filed.review_id).unwrap();
    let queue = core.review_queue().unwrap();
    assert_eq!(queue.new, 20.0);
    assert_eq!(
        item(&core, "w00").cards.unwrap().recall.unwrap().reviews,
        0.0
    );

    assert!(
        core.review_card("write:学", 3.0, 0.0).is_err(),
        "write is graded where it is written"
    );
    assert!(core.review_card("read:gone", 3.0, 0.0).is_err());
    assert!(core.review_card("read:w01", 5.0, 0.0).is_err());
}

/// The Words deck's settings, everything else at its default.
fn set_words_deck(core: &Core, cap: Option<f64>, order: Option<ReviewOrder>) {
    let mut settings = core.get_review_settings().unwrap();
    settings.decks.words = Some(DeckSettings {
        new_per_day: 20.0,
        reviews_per_day: cap,
        review_order: order,
        strokes: None,
    });
    core.set_review_settings(&settings).unwrap();
}

fn review_cards(core: &Core) -> Vec<String> {
    core.review_queue()
        .unwrap()
        .cards
        .into_iter()
        .filter(|c| c.queue == QueueKind::Review)
        .map(|c| c.card)
        .collect()
}

#[test]
fn the_words_deck_serves_its_reviews_in_the_order_it_is_set_to() {
    // `a` is Easy on its first review: long stability, due first, but well
    // remembered by now. `b` graduated later through two Good steps: short
    // stability, due later, and weaker now.
    let clock = Rc::new(Cell::new(T0 + 14.0 * DAY));
    let core = open(clock);
    core.apply_remote(&[
        added(1, "a", "gato"),
        added(2, "b", "perro"),
        reviewed(3, "ra", "read:a", T0, 4),
        reviewed(4, "rb1", "read:b", T0 + 7.0 * DAY, 3),
        reviewed(5, "rb2", "read:b", T0 + 7.0 * DAY + 600_000.0, 3),
    ])
    .unwrap();
    let a = item(&core, "a").cards.unwrap().read.unwrap();
    let b = item(&core, "b").cards.unwrap().read.unwrap();
    assert!(a.retrievability > b.retrievability && a.due < b.due);

    assert_eq!(
        review_cards(&core),
        ["read:b", "read:a"],
        "weakest by default"
    );
    for (order, expected) in [
        (ReviewOrder::Weakest, ["read:b", "read:a"]),
        (ReviewOrder::Strongest, ["read:a", "read:b"]),
        (ReviewOrder::Due, ["read:a", "read:b"]),
    ] {
        set_words_deck(&core, None, Some(order));
        assert_eq!(review_cards(&core), expected, "{order:?}");
    }
}

/// Four words with a `read` card owed in the review state (their `recall`
/// and `listen` entered and new), one with a learning step owed, and five
/// never reviewed.
fn backlog_core() -> Core {
    let now = T0 + 20.0 * DAY;
    let core = open(Rc::new(Cell::new(now)));
    let mut log: Vec<Value> = (0..10)
        .map(|i| added(i + 1, &format!("w{i}"), &format!("t{i}")))
        .collect();
    for i in 0..4 {
        log.push(reviewed(
            20 + i,
            &format!("r{i}"),
            &format!("read:w{i}"),
            T0 + f64::from(i) * 1000.0,
            4,
        ));
    }
    // Again on a new card: a one-minute step, owed four minutes ago.
    log.push(reviewed(30, "rl", "read:w4", now - 300_000.0, 1));
    core.apply_remote(&log).unwrap();
    core
}

#[test]
fn without_a_cap_every_owed_card_is_due() {
    let core = backlog_core();
    let queue = core.review_queue().unwrap();
    assert_eq!(queue.due, 5.0);
    assert_eq!(queue.owed, 5.0);
    // Five unreviewed `read` cards, and the Easy words' recall and listen.
    assert_eq!(queue.new, 13.0);
    assert_eq!(queue.cards[0].queue, QueueKind::Learning);
    let decks = core.review_decks().unwrap();
    assert_eq!((decks[0].due, decks[0].owed), (5.0, 5.0));
}

#[test]
fn a_review_cap_holds_back_reviews_and_new_cards_but_never_a_learning_step() {
    let core = backlog_core();
    set_words_deck(&core, Some(2.0), None);
    let queue = core.review_queue().unwrap();
    assert_eq!(queue.due, 3.0, "the learning step and two reviews");
    assert_eq!(queue.owed, 5.0, "what is owed, the cap ignored");
    assert_eq!(queue.new, 0.0, "no new card while reviews wait");
    let kinds: Vec<QueueKind> = queue.cards.iter().map(|c| c.queue).collect();
    assert_eq!(
        kinds,
        [QueueKind::Learning, QueueKind::Review, QueueKind::Review]
    );
    let decks = core.review_decks().unwrap();
    assert_eq!((decks[0].due, decks[0].owed), (3.0, 5.0));

    // A cap of nothing leaves the learning step.
    set_words_deck(&core, Some(0.0), None);
    let queue = core.review_queue().unwrap();
    assert_eq!((queue.due, queue.owed, queue.new), (1.0, 5.0, 0.0));

    // A cap the backlog fits in holds nothing back, new cards included.
    set_words_deck(&core, Some(4.0), None);
    let queue = core.review_queue().unwrap();
    assert_eq!((queue.due, queue.owed, queue.new), (5.0, 5.0, 13.0));
}

#[test]
fn a_review_cap_spends_reviews_filed_earlier_today_but_not_learning_steps() {
    let core = backlog_core();
    set_words_deck(&core, Some(3.0), None);
    assert_eq!(review_cards(&core).len(), 3);

    // The learning step, graded: its state before was learning, so the cap
    // is untouched.
    core.review_card("read:w4", 3.0, 1000.0).unwrap();
    assert_eq!(review_cards(&core).len(), 3);

    // A review card graded spends one; three are left owed, two may show.
    let head = review_cards(&core)[0].clone();
    core.review_card(&head, 3.0, 1000.0).unwrap();
    let queue = core.review_queue().unwrap();
    assert_eq!(review_cards(&core).len(), 2);
    assert_eq!(queue.owed, 3.0);
    assert_eq!(queue.new, 0.0, "one review still waits");

    // A lapse spends one too: it was in the review state when graded.
    let head = review_cards(&core)[0].clone();
    let lapse = core.review_card(&head, 1.0, 1000.0).unwrap();
    let queue = core.review_queue().unwrap();
    assert_eq!(
        queue
            .cards
            .iter()
            .filter(|c| c.queue == QueueKind::Review)
            .count(),
        1,
        "two left owed, one may show"
    );
    assert_eq!(queue.new, 0.0);

    // An undone review gives its place back.
    core.undo_card_review(&lapse.review_id).unwrap();
    assert_eq!(review_cards(&core).len(), 2);
}

#[test]
fn practice_and_a_word_card_review_count_as_study_time() {
    let clock = Rc::new(Cell::new(T0));
    let core = open(clock);
    core.apply_remote(&[added(1, "w", "gato")]).unwrap();
    core.review_card("read:w", 3.0, 30_000.0).unwrap();
    core.review_card("read:w", 3.0, 30_000.0).unwrap();
    let review: Vec<(f64, f64)> = core
        .study_sessions(0.0)
        .unwrap()
        .iter()
        .filter(|s| s.mode.as_str() == "review")
        .map(|s| (s.minutes, s.reviews))
        .collect();
    assert_eq!(review, [(1.0, 2.0)], "two reviews, a minute between them");
    let day = core.daily_activity().unwrap();
    assert_eq!(day.last().unwrap().reviewed, 2.0);
}

#[test]
fn review_minutes_outlive_a_deleted_word_in_either_arrival_order() {
    let log = vec![
        added(1, "w", "gato"),
        rev_ms(2, "r1", "read:w", T0 + 1000.0, 30_000),
        rev_ms(3, "r2", "recall:w", T0 + 2000.0, 30_000),
        row(
            4,
            "del",
            "itemDeleted",
            T0 + 3000.0,
            "devA",
            json!({ "itemId": "w" }),
        ),
        rev_ms(5, "r3", "read:w", T0 + 4000.0, 30_000),
    ];
    for order in [log.clone(), log.iter().rev().cloned().collect()] {
        let core = open(Rc::new(Cell::new(T0 + DAY)));
        core.apply_remote(&order).unwrap();
        assert!(core.get_item("w").unwrap().is_none());
        let review: Vec<(f64, f64)> = core
            .study_sessions(0.0)
            .unwrap()
            .iter()
            .filter(|s| s.mode.as_str() == "review")
            .map(|s| (s.minutes, s.reviews))
            .collect();
        assert_eq!(
            review,
            [(1.5, 3.0)],
            "the deleted word's minutes and reviews are kept"
        );
    }
}

fn rev_ms(seq: u32, id: &str, card: &str, at: f64, ms: u32) -> Value {
    row(
        seq,
        id,
        "cardReviewed",
        at,
        "devB",
        json!({ "card": card, "grade": 3, "durationMs": ms }),
    )
}

fn backlog(core: &Core) -> Vec<(String, f64)> {
    core.deck_history()
        .unwrap()
        .into_iter()
        .map(|d| (d.day, d.due))
        .collect()
}

fn day(at: f64) -> String {
    sapling_domain::LocalDay::local_day(&Utc, at)
}

#[test]
fn the_backlog_counts_a_card_from_its_due_until_its_next_review() {
    // When an Easy first review makes the card due.
    let probe = open(Rc::new(Cell::new(T0 + DAY)));
    probe
        .apply_remote(&[added(1, "w", "gato"), reviewed(2, "r1", "read:w", T0, 4)])
        .unwrap();
    let due = read_of(&probe, "w")["due"].as_f64().unwrap();
    assert!(due > T0 + 2.0 * DAY);

    let late = due + 3.0 * DAY;
    let core = open(Rc::new(Cell::new(late + DAY)));
    core.apply_remote(&[
        added(1, "w", "gato"),
        reviewed(2, "r1", "read:w", T0, 4),
        reviewed(3, "r2", "read:w", late, 3),
        // Suspended now: none of its days count.
        added(4, "s", "perro"),
        reviewed(5, "rs", "read:s", T0 + 1000.0, 1),
        row(
            6,
            "st",
            "cardStatusSet",
            T0 + 2000.0,
            "devA",
            json!({ "card": "read:s", "status": "suspended" }),
        ),
        // Deleted: its reviews leave with it.
        added(7, "d", "casa"),
        reviewed(8, "rd", "read:d", T0 + 3000.0, 1),
        row(
            9,
            "del",
            "itemDeleted",
            T0 + 4000.0,
            "devA",
            json!({ "itemId": "d" }),
        ),
    ])
    .unwrap();
    assert_eq!(
        backlog(&core),
        [
            (day(T0), 0.0),
            (day(due), 1.0),
            (day(late), 0.0),
            (day(late + DAY), 0.0),
        ]
    );
    // Before the next review lands, the card is still owed today.
    let open_ended = open(Rc::new(Cell::new(late)));
    open_ended
        .apply_remote(&[added(1, "w", "gato"), reviewed(2, "r1", "read:w", T0, 4)])
        .unwrap();
    assert_eq!(
        backlog(&open_ended),
        [(day(T0), 0.0), (day(due), 1.0), (day(late), 1.0)]
    );
}

#[test]
fn learning_steps_within_a_day_leave_no_backlog() {
    let core = open(Rc::new(Cell::new(T0 + 2.0 * 3_600_000.0)));
    core.apply_remote(&[
        added(1, "w", "gato"),
        reviewed(2, "l1", "read:w", T0, 1),
        reviewed(3, "l2", "read:w", T0 + 300_000.0, 3),
        reviewed(4, "l3", "read:w", T0 + 1_500_000.0, 4),
    ])
    .unwrap();
    assert!(read_of(&core, "w")["due"].as_f64().unwrap() > T0 + DAY);
    assert_eq!(backlog(&core), [(day(T0), 0.0)]);
    assert!(open(Rc::new(Cell::new(T0)))
        .deck_history()
        .unwrap()
        .is_empty());
}

#[test]
fn the_deck_history_counts_cards_from_their_first_review_and_mature_ones_while_stable() {
    // Easy at every due date until the card is mature, then a lapse.
    let probe = open(Rc::new(Cell::new(T0 + 400.0 * DAY)));
    let mut log = vec![added(1, "w", "gato")];
    let mut at = T0;
    let mut matured_at = None;
    for seq in 2..20 {
        log.push(reviewed(seq, &format!("r{seq}"), "read:w", at, 4));
        probe.apply_remote(&log).unwrap();
        let read = read_of(&probe, "w");
        if read["stability"].as_f64().unwrap() >= sapling_srs::MATURE_STABILITY_DAYS {
            matured_at = Some(at);
            break;
        }
        at = read["due"].as_f64().unwrap();
    }
    let matured_at = matured_at.expect("Easy reviews make a card mature");
    let lapse_at = matured_at + 10.0 * DAY;
    log.push(reviewed(40, "lapse", "read:w", lapse_at, 1));
    // A second card enters a day in, and never matures.
    log.push(added(41, "x", "perro"));
    log.push(reviewed(42, "x1", "read:x", T0 + DAY, 3));

    let now = lapse_at + 1000.0;
    let core = open(Rc::new(Cell::new(now)));
    core.apply_remote(&log).unwrap();
    assert!(
        read_of(&core, "w")["stability"].as_f64().unwrap() < sapling_srs::MATURE_STABILITY_DAYS
    );
    let history = core.deck_history().unwrap();
    let on = |at: f64| {
        let day = day(at);
        let row = history.iter().rev().find(|d| d.day <= day).unwrap();
        (row.cards, row.mature)
    };
    assert_eq!(history.first().unwrap().day, day(T0));
    assert_eq!(on(T0), (1.0, 0.0));
    assert_eq!(on(T0 + DAY), (2.0, 0.0));
    assert_eq!(on(matured_at - DAY), (2.0, 0.0));
    assert_eq!(on(matured_at), (2.0, 1.0));
    assert_eq!(on(lapse_at - DAY), (2.0, 1.0));
    assert_eq!(on(now), (2.0, 0.0));
    assert_eq!(history.last().unwrap().day, day(now));
}

#[test]
fn characters_are_a_skill_of_their_own_where_a_word_has_a_reading() {
    let clock = Rc::new(Cell::new(T0 + DAY));
    let core = open(clock);
    let mut student = added(1, "w", "学生");
    student["payload"]["romanization"] = json!("xuésheng");
    core.apply_remote(&[
        student,
        added(2, "plain", "gato"),
        added(3, "unread", "书"),
        // Practice answers from before Review: read, never script.
        row(
            4,
            "e4",
            "itemReviewed",
            T0,
            "devA",
            json!({ "device": "devA", "at": T0, "itemId": "w", "grade": 4 }),
        ),
    ])
    .unwrap();
    let cards = item(&core, "w").cards.unwrap();
    assert_eq!(cards.read.unwrap().reviews, 1.0);
    let script = cards.script.unwrap();
    assert_eq!(script.reviews, 0.0);
    assert!(script.entered, "read is a week stable");
    assert!(item(&core, "plain").cards.unwrap().script.is_none());
    let unread = |core: &Core| item(core, "unread").cards.unwrap().script;
    assert!(unread(&core).is_none(), "no reading to hide");

    let queue = core.review_queue().unwrap();
    let faces = |id: &str| {
        let card = queue.cards.iter().find(|c| c.card == id).unwrap();
        (card.front.clone(), card.back.clone())
    };
    let (front, back) = faces("script:w");
    assert!(!front.contains(&Face::Reading) && back.contains(&Face::Reading));
    assert!(faces("read:plain").0.contains(&Face::Reading));

    // Failing the characters costs the word nothing on read.
    let before = read_of(&core, "w");
    core.review_card("script:w", 1.0, 0.0).unwrap();
    assert_eq!(read_of(&core, "w"), before);

    // A Chinese learner's device romanizes a word that stores no reading.
    let profile = serde_json::from_value(json!({
        "nativeLanguage": "English", "targetLanguage": "Mandarin Chinese",
        "targetLanguageTag": "zh-CN", "level": "beginner", "interests": [],
        "model": "m", "createdAt": T0
    }))
    .unwrap();
    core.save_profile(&profile).unwrap();
    assert!(unread(&core).is_some());
}
