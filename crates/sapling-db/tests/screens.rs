//! Home and Activity, each one read over a real store.

use std::cell::Cell;
use std::rc::Rc;

use sapling_db::cards::DeckSummary;
use sapling_db::screens::{Home, Recommendation, Resume};
use sapling_db::Core;
use sapling_domain::cards::Deck;
use sapling_domain::types::StudyMode;
use sapling_domain::Utc;
use sapling_store::rusqlite_sql::RusqliteSql;
use serde_json::{json, Value};

/// 2024-03-10T10:00:00Z.
const T0: f64 = 1_710_064_800_000.0;
const MIN: f64 = 60_000.0;
const DAY: f64 = 86_400_000.0;

struct Rig {
    core: Core,
    clock: Rc<Cell<f64>>,
    seq: Cell<u32>,
}

impl Rig {
    fn new(target: &str) -> Rig {
        let clock = Rc::new(Cell::new(T0));
        let (now, next) = (clock.clone(), Cell::new(0));
        let core = Core::open(
            Box::new(RusqliteSql::in_memory().expect("in-memory sqlite")),
            "devA",
            move || now.get(),
            move || {
                next.set(next.get() + 1);
                format!("local-{}", next.get())
            },
            Utc,
        )
        .expect("schema applies");
        let rig = Rig {
            core,
            clock,
            seq: Cell::new(0),
        };
        rig.log(
            "profileUpdated",
            T0 - 90.0 * DAY,
            json!({
                "nativeLanguage": "English", "targetLanguage": target,
                "level": "beginner", "interests": [], "model": "m", "createdAt": T0
            }),
        );
        rig
    }

    fn log(&self, kind: &str, at: f64, payload: Value) {
        let seq = self.seq.get() + 1;
        self.seq.set(seq);
        let event = json!({
            "seq": seq, "id": format!("e{seq}"), "type": kind,
            "at": at, "device": "devB", "payload": payload
        });
        assert_eq!(self.core.apply_remote(&[event]).unwrap(), 1);
    }

    fn word(&self, id: &str, term: &str, at: f64) {
        let word = json!({
            "id": id, "kind": "vocab", "term": term, "meaning": "m", "introducedAt": at
        });
        self.log("itemAdded", at, word);
    }

    fn answer(&self, at: f64, verdict: &str) {
        self.log(
            "resultLogged",
            at,
            json!({ "challengeId": "c", "verdict": verdict, "answerGiven": "a", "at": at }),
        );
    }

    fn conversation(&self, id: &str, topic: Value, at: f64) {
        let mut scene = json!({
            "id": id, "createdAt": at,
            "scenario": { "setting": "A café", "teacherRole": "waiter", "learnerRole": "guest", "firstSpeaker": "learner" }
        });
        if !topic.is_null() {
            scene["topic"] = topic;
        }
        self.log("conversationStarted", at, scene);
    }

    fn text(&self, id: &str, at: f64, media: Option<Value>) {
        let mut text = json!({
            "id": id, "title": id, "source": "imported",
            "segments": [{ "text": "Hola." }], "createdAt": at
        });
        if let Some(media) = media {
            text["media"] = media;
        }
        self.log("textAdded", at, text);
    }

    fn home(&self) -> Home {
        self.core.home(true).unwrap().expect("a profile")
    }
}

#[test]
fn home_waits_for_a_profile() {
    let core = Core::open(
        Box::new(RusqliteSql::in_memory().unwrap()),
        "devA",
        || T0,
        || "id".to_owned(),
        Utc,
    )
    .unwrap();
    assert_eq!(core.home(true).unwrap(), None);
}

#[test]
fn home_recommends_the_next_step_along_the_way() {
    let rig = Rig::new("Spanish");
    let without_a_key = rig.core.home(false).unwrap().unwrap();
    assert_eq!(without_a_key.recommendation, Recommendation::AddKey);
    assert_eq!(rig.home().recommendation, Recommendation::PlantWords);

    rig.word("w", "gato", T0);
    let home = rig.home();
    assert_eq!(home.recommendation, Recommendation::Review { cards: 1.0 });
    assert!(!home.can_write_story);

    rig.core.review_card("read:w", 4.0, 1000.0).unwrap();
    let home = rig.home();
    assert_eq!(home.recommendation, Recommendation::Practise);
    assert_eq!(home.reviewed_today, 1.0);
    assert!(home.can_write_story);
    assert!(!rig.core.home(false).unwrap().unwrap().can_write_story);

    let rig = Rig::new("Spanish");
    rig.word("w", "gato", T0);
    rig.log(
        "cardStatusSet",
        T0,
        json!({ "card": "read:w", "status": "suspended" }),
    );
    assert_eq!(rig.home().recommendation, Recommendation::Explore);
}

#[test]
fn the_writing_deck_counts_only_for_chinese() {
    let decks = |target: &str| {
        let rig = Rig::new(target);
        rig.word("w", "学生", T0 - DAY);
        rig.log(
            "cardReviewed",
            T0 - DAY,
            json!({ "card": "read:w", "grade": 4, "durationMs": 1000 }),
        );
        let decks = rig.core.review_decks().unwrap();
        let cards: f64 = decks.iter().map(|deck| deck.due + deck.new).sum();
        assert_eq!(rig.home().recommendation, Recommendation::Review { cards });
        decks
    };
    let named = |decks: &[DeckSummary]| decks.iter().map(|d| (d.deck, d.new)).collect::<Vec<_>>();
    assert_eq!(named(&decks("Japanese")), [(Deck::Words, 2.0)]);
    // A Chinese word also has its characters to read, and 学 to build; 生 is one
    // shape.
    for chinese in ["Mandarin Chinese", "zh-TW", "中文"] {
        assert_eq!(
            named(&decks(chinese)),
            [(Deck::Words, 3.0), (Deck::Writing, 1.0)]
        );
    }
}

#[test]
fn home_resumes_the_three_newest_texts_and_conversations() {
    let rig = Rig::new("Spanish");
    rig.text("old", T0 - 9.0 * DAY, None);
    rig.text("prose", T0 - 3.0 * DAY, None);
    rig.text(
        "video",
        T0 - DAY,
        Some(json!({ "kind": "youtube", "videoId": "v" })),
    );
    rig.conversation("c1", json!("  "), T0 - 2.0 * DAY);
    let conversation = |title: &str, turns: f64| Resume::Conversation {
        id: "c1".into(),
        title: title.into(),
        turns,
    };
    let reading = |id: &str, recorded: bool| Resume::Reading {
        id: id.into(),
        title: id.into(),
        recorded,
    };
    assert_eq!(
        rig.home().resume,
        [
            reading("video", true),
            conversation("A café", 0.0),
            reading("prose", false)
        ]
    );

    // A turn moves its conversation up.
    let turn = json!({
        "conversationId": "c1", "index": 0,
        "teacher": { "role": "teacher", "reply": { "text": "Hola" }, "translation": "Hi", "actions": [] }
    });
    rig.log("turnAdded", T0, turn);
    assert_eq!(rig.home().resume[0], conversation("A café", 1.0));
}

#[test]
fn the_streak_is_over_three_days_after_the_last_active_one_on_both_screens() {
    let rig = Rig::new("Spanish");
    for ago in [6.0, 3.0, 2.0] {
        rig.answer(T0 - ago * DAY, "correct");
    }
    let streaks = || {
        let activity = rig.core.activity().unwrap();
        (rig.home().streak, activity.streak, activity.longest_streak)
    };
    assert_eq!(streaks(), (3, 3, 3));
    rig.clock.set(T0 + DAY);
    assert_eq!(streaks(), (0, 0, 3));
    rig.clock.set(T0 + 30.0 * DAY);
    assert_eq!(streaks(), (0, 0, 3));
}

#[test]
fn home_counts_the_week_and_the_garden() {
    let rig = Rig::new("Spanish");
    rig.word("a", "gato", T0 - 6.0 * DAY);
    rig.word("b", "pan", T0 - 7.0 * DAY);
    rig.answer(T0, "wrong");
    rig.core.review_card("read:a", 4.0, 1000.0).unwrap();
    let home = rig.home();
    let totals: Vec<f64> = home.week.iter().map(|day| day.total).collect();
    assert_eq!(totals, [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 2.0]);
    assert_eq!(home.week[6].day, "2024-03-10");
    let garden = home.garden;
    assert_eq!((garden.words, garden.new), (2, 1));
    assert_eq!(garden.young + garden.solid, 1);
}

#[test]
fn activity_sums_days_and_months_and_keeps_each_days_study_log() {
    let rig = Rig::new("Spanish");
    let february = T0 - 12.0 * DAY;
    rig.word("w", "gato", february);
    for verdict in ["correct", "almost", "wrong"] {
        rig.answer(february, verdict);
    }
    rig.answer(T0, "correct");
    // Study time alone: a day with a log, but not an active one.
    let read = |at: f64, ms: f64| rig.log("studied", at, json!({ "textId": "t", "ms": ms }));
    read(T0 - DAY, 90_000.0);
    read(T0 - DAY + 120.0 * MIN, 30_000.0);

    let activity = rig.core.activity().unwrap();
    assert_eq!(activity.today, "2024-03-10");
    assert_eq!((activity.active_days, activity.answers), (2, 4.0));
    assert_eq!((activity.streak, activity.longest_streak), (1, 1));

    let days: Vec<(&str, f64, u8, f64)> = activity
        .days
        .iter()
        .map(|d| (d.counts.day.as_str(), d.total, d.shade, d.minutes))
        .collect();
    assert_eq!(
        days,
        [
            ("2024-02-27", 4.0, 4, 0.0),
            ("2024-03-09", 0.0, 0, 2.0),
            ("2024-03-10", 1.0, 4, 0.0),
        ]
    );
    let log: Vec<(StudyMode, f64)> = activity.days[1]
        .sessions
        .iter()
        .map(|session| (session.mode, session.minutes))
        .collect();
    assert_eq!(log, [(StudyMode::Input, 1.5), (StudyMode::Input, 0.5)]);

    let months: Vec<(&str, usize, f64, f64, f64)> = activity
        .months
        .iter()
        .map(|m| {
            (
                m.month.as_str(),
                m.active_days,
                m.answers,
                m.accepted,
                m.added,
            )
        })
        .collect();
    assert_eq!(
        months,
        [("2024-02", 1, 3.0, 2.0, 1.0), ("2024-03", 1, 1.0, 1.0, 0.0)]
    );
    assert_eq!(activity.deck, None);
}
