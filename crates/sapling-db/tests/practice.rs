//! The live practice session: what it serves, when it waits or ends, what an
//! answer files, and the refill it plans.

use std::cell::Cell;
use std::rc::Rc;

use serde_json::{json, Value};

use sapling_challenges::brief::RefillPlan;
use sapling_challenges::stream::MATCH_PAIRS_EVERY;
use sapling_challenges::{Challenge, ChallengeAnswer};
use sapling_db::practice::{
    PracticeChallenge, PracticeConditions, PracticeDevice, PracticeEnd, PracticeStep,
};
use sapling_db::Core;
use sapling_domain::events::{ChallengeAdded, ItemAdded, Payload};
use sapling_domain::types::{ItemKind, Profile, ReadingText, Verdict};
use sapling_domain::Utc;
use sapling_store::rusqlite_sql::RusqliteSql;

const NOW: f64 = 1_710_000_000_000.0;
const ONLINE: PracticeConditions = PracticeConditions {
    can_write: true,
    refilling: false,
};
const OFFLINE: PracticeConditions = PracticeConditions {
    can_write: false,
    refilling: false,
};
const REFILLING: PracticeConditions = PracticeConditions {
    can_write: true,
    refilling: true,
};

struct Rig {
    core: Core,
    clock: Rc<Cell<f64>>,
}

impl Rig {
    /// A learner with these words, each learnt in Review once, and a
    /// session started.
    fn learnt(words: &[&str]) -> Rig {
        Rig::reviewed(words, 3.0)
    }

    fn reviewed(words: &[&str], grade: f64) -> Rig {
        let rig = Rig::new();
        for word in words {
            rig.add(word);
            rig.core
                .review_card(&format!("read:{word}"), grade, 0.0)
                .unwrap();
            rig.tick(1_000.0);
        }
        rig.start();
        rig
    }

    fn new() -> Rig {
        let clock = Rc::new(Cell::new(NOW));
        let (now, next) = (Rc::clone(&clock), Cell::new(0));
        let core = Core::open(
            Box::new(RusqliteSql::in_memory().unwrap()),
            "dev-test",
            move || now.get(),
            move || {
                next.set(next.get() + 1);
                format!("e{}", next.get())
            },
            Utc,
        )
        .unwrap();
        core.save_profile(&profile("Spanish")).unwrap();
        Rig { core, clock }
    }

    fn add(&self, word: &str) {
        self.core
            .commit(Payload::ItemAdded(ItemAdded {
                id: word.to_owned(),
                kind: ItemKind::Vocab,
                term: word.to_owned(),
                meaning: format!("meaning of {word}"),
                romanization: None,
                notes: None,
                introduced_at: NOW,
            }))
            .unwrap();
    }

    fn start(&self) {
        self.core.start_practice(PracticeDevice::default(), Some(7));
    }

    fn tick(&self, ms: f64) {
        self.clock.set(self.clock.get() + ms);
    }

    fn pool(&self, challenge: Value) {
        self.core
            .commit(Payload::ChallengeAdded(ChallengeAdded {
                challenge: Some(challenge),
                generated_at: NOW,
                topic: None,
            }))
            .unwrap();
    }

    fn next(&self, conditions: PracticeConditions) -> PracticeStep {
        self.core.next_challenge(conditions).unwrap()
    }

    fn served(&self, conditions: PracticeConditions) -> PracticeChallenge {
        match self.next(conditions) {
            PracticeStep::Challenge(step) => *step,
            other => panic!("{other:?}"),
        }
    }

    fn ended(&self, conditions: PracticeConditions) -> (PracticeEnd, Option<String>) {
        match self.next(conditions) {
            PracticeStep::Ended { reason, message } => (reason, message),
            other => panic!("{other:?}"),
        }
    }

    fn waits(&self, conditions: PracticeConditions) -> bool {
        match self.next(conditions) {
            PracticeStep::Waiting { refill } => refill,
            other => panic!("{other:?}"),
        }
    }

    fn plan(&self) -> RefillPlan {
        self.core
            .plan_refill()
            .unwrap()
            .expect("something to write")
    }

    fn count(&self, table: &str) -> f64 {
        let rows = self
            .core
            .query(&format!("SELECT count(*) AS n FROM {table}"), &[]);
        rows.unwrap()[0].f64("n").unwrap()
    }

    /// The kinds the log holds after its first `skip` events.
    fn logged(&self, skip: f64) -> Vec<String> {
        let export: Value = serde_json::from_str(&self.core.export_data().unwrap()).unwrap();
        let events = export["events"].as_array().unwrap().iter();
        events
            .skip(skip as usize)
            .map(|event| event["type"].as_str().unwrap().to_owned())
            .collect()
    }
}

fn profile(target: &str) -> Profile {
    serde_json::from_value(
        json!({ "nativeLanguage": "English", "targetLanguage": target,
        "level": "beginner", "interests": [], "about": "  ", "model": "m", "createdAt": NOW }),
    )
    .unwrap()
}

fn recognize(id: &str, word: &str) -> Value {
    json!({ "id": id, "type": "multiple-choice", "direction": "toNative", "prompt": word,
        "options": ["right", "b", "c", "d"], "correctIndex": 0, "itemIds": [word] })
}

fn choose(index: usize) -> ChallengeAnswer {
    serde_json::from_value(json!({ "type": "multiple-choice", "answer": { "index": index } }))
        .unwrap()
}

#[test]
fn it_serves_every_word_before_one_again_and_never_the_same_row_twice() {
    let rig = Rig::learnt(&["pan", "gato"]);
    for (id, word) in [("c1", "pan"), ("c2", "gato"), ("c3", "gato")] {
        rig.pool(recognize(id, word));
    }
    let mut seen = Vec::new();
    for _ in 0..3 {
        let step = rig.served(OFFLINE);
        assert!(step.reviews && step.pooled && !step.refill);
        assert_eq!(step.terms, step.challenge.item_ids());
        seen.push(step.challenge.id().to_owned());
        rig.core.answer_challenge(&choose(0)).unwrap();
    }
    assert_ne!(seen[2], "c1", "a word served moves behind the other");
    seen.sort();
    assert_eq!(seen, ["c1", "c2", "c3"]);
    assert_eq!(rig.ended(OFFLINE), (PracticeEnd::Offline, None));
}

#[test]
fn an_answer_files_its_result_and_stamp_once_and_no_review() {
    let rig = Rig::learnt(&["pan"]);
    rig.pool(recognize("c1", "pan"));
    let cards = rig.core.get_item("pan").unwrap().unwrap().cards;
    assert!(
        rig.core.answer_challenge(&choose(0)).is_err(),
        "nothing shown"
    );
    rig.served(OFFLINE);
    let before = rig.count("events");
    let graded = rig.core.answer_challenge(&choose(1)).unwrap();
    assert_eq!(graded.verdict, Verdict::Wrong);
    assert!(
        rig.core.answer_challenge(&choose(0)).is_err(),
        "already answered"
    );
    assert_eq!(rig.logged(before), ["resultLogged", "challengeServed"]);
    assert_eq!(rig.core.get_item("pan").unwrap().unwrap().cards, cards);
    let row = &rig.core.query("SELECT * FROM challenges", &[]).unwrap()[0];
    assert_eq!(row.f64("timesServed").unwrap(), 1.0);
}

#[test]
fn a_skip_is_a_miss_that_shows_the_answer() {
    let rig = Rig::learnt(&["pan"]);
    rig.pool(recognize("c1", "pan"));
    rig.served(OFFLINE);
    let graded = rig.core.skip_challenge().unwrap();
    assert_eq!(graded.verdict, Verdict::Wrong);
    assert_eq!(graded.feedback.correct_answer_text, "right");
    let summary = rig.core.practice_summary().unwrap();
    assert_eq!((summary.answered, summary.accepted), (1, 0));
}

#[test]
fn an_overturn_accepts_the_answer_once() {
    let rig = Rig::learnt(&["pan"]);
    rig.pool(recognize("c1", "pan"));
    rig.served(OFFLINE);
    assert!(rig.core.dispute().unwrap().is_none(), "not answered");
    rig.core.answer_challenge(&choose(1)).unwrap();
    let dispute = rig.core.dispute().unwrap().unwrap();
    assert_eq!(dispute.verdict, Verdict::Wrong);
    let overturn = || {
        rig.core
            .overturn_answer(dispute.challenge.id(), dispute.answered_at)
            .unwrap()
    };
    let before = rig.count("events");
    assert!(overturn());
    assert!(!overturn());
    assert_eq!(rig.logged(before), ["resultOverturned"]);
    assert_eq!(rig.core.practice_summary().unwrap().accepted, 1);
}

#[test]
fn a_late_overturn_lands_on_the_answer_it_is_about() {
    let rig = Rig::learnt(&["pan", "gato"]);
    rig.pool(recognize("c1", "pan"));
    rig.pool(recognize("c2", "gato"));
    rig.served(OFFLINE);
    rig.core.answer_challenge(&choose(1)).unwrap();
    let asked = rig.core.dispute().unwrap().unwrap();
    rig.tick(1_000.0);
    rig.served(OFFLINE);
    rig.core.answer_challenge(&choose(1)).unwrap();
    let id = asked.challenge.id();
    assert!(!rig
        .core
        .overturn_answer(id, asked.answered_at + 1.0)
        .unwrap());
    assert!(rig.core.overturn_answer(id, asked.answered_at).unwrap());
    let current = rig.core.dispute().unwrap().unwrap();
    assert_ne!(current.challenge.id(), id);
    assert_eq!(current.verdict, Verdict::Wrong);

    rig.start();
    assert!(!rig.core.overturn_answer(id, asked.answered_at).unwrap());
}

#[test]
fn a_reported_challenge_is_never_served_again() {
    let rig = Rig::learnt(&["pan"]);
    rig.pool(recognize("c1", "pan"));
    rig.served(OFFLINE);
    rig.core.report_challenge().unwrap();
    rig.start();
    assert_eq!(rig.ended(OFFLINE).0, PracticeEnd::Offline);
}

#[test]
fn a_match_round_follows_every_fourth_early_word_and_is_filed_without_a_stamp() {
    let words = ["pan", "gato", "casa", "agua", "mesa"];
    let rig = Rig::reviewed(&words, 1.0);
    for word in words {
        rig.pool(recognize(word, word));
    }
    for _ in 0..MATCH_PAIRS_EVERY {
        assert!(rig.served(OFFLINE).reviews);
        rig.core.answer_challenge(&choose(0)).unwrap();
    }
    let round = rig.served(OFFLINE);
    assert!(matches!(round.challenge, Challenge::MatchPairs(_)));
    assert!(!round.reviews && !round.pooled);
    let before = rig.count("events");
    let answer = json!({ "type": "match-pairs", "answer": { "mistakes": 0 } });
    rig.core
        .answer_challenge(&serde_json::from_value(answer).unwrap())
        .unwrap();
    assert_eq!(rig.logged(before), ["resultLogged"]);
    assert!(rig.served(OFFLINE).reviews);
}

#[test]
fn it_says_why_there_is_nothing() {
    let rig = Rig::new();
    assert!(rig.core.next_challenge(ONLINE).is_err(), "not started");
    rig.start();
    assert_eq!(rig.ended(ONLINE).0, PracticeEnd::NoWords);
    rig.add("pan");
    assert_eq!(rig.ended(ONLINE).0, PracticeEnd::NothingReviewed);
}

/// Not only today's words, or the answer is the one just reviewed.
#[test]
fn a_word_stays_in_practice_after_the_day_of_its_review() {
    let rig = Rig::learnt(&["pan"]);
    rig.pool(recognize("c1", "pan"));
    rig.tick(30.0 * 24.0 * 60.0 * 60.0 * 1_000.0);
    rig.start();
    assert_eq!(rig.served(OFFLINE).challenge.id(), "c1");
}

#[test]
fn each_stream_draws_its_own_order() {
    let words = ["pan", "gato", "casa", "agua", "mesa"];
    let rig = Rig::learnt(&words);
    for word in words {
        rig.pool(recognize(word, word));
    }
    let first = |seed| {
        rig.core
            .start_practice(PracticeDevice::default(), Some(seed));
        rig.served(OFFLINE).challenge.id().to_owned()
    };
    let firsts: std::collections::HashSet<String> = (0..60).map(first).collect();
    assert_eq!(firsts.len(), words.len(), "{firsts:?}");
}

#[test]
fn a_stream_with_nothing_waits_for_its_batch_and_is_served_from_it() {
    let rig = Rig::learnt(&["pan"]);
    assert!(rig.waits(ONLINE), "asks for a top-up");
    assert!(!rig.waits(REFILLING), "one is under way");
    let plan = rig.plan();
    assert_eq!(plan.request.wants.len(), 2);
    assert_eq!(plan.request.profile.about, None);
    let known = &plan.request.known_items;
    assert_eq!(known[0].term, "pan");
    let batch = [Challenge::from_value(recognize("c1", "pan")).unwrap()];
    assert_eq!(rig.core.store_refill("another", &batch).unwrap(), 0);
    assert_eq!(rig.core.store_refill(&plan.id, &batch).unwrap(), 1);
    let step = rig.served(ONLINE);
    assert_eq!(step.challenge.id(), "c1");
    assert!(
        step.refill,
        "the last row is on screen, so the word wants more"
    );
}

#[test]
fn a_word_a_batch_dropped_is_asked_for_once_until_the_learner_tries_again() {
    let rig = Rig::learnt(&["pan"]);
    let plan = rig.plan();
    rig.core.store_refill(&plan.id, &[]).unwrap();
    assert!(rig.core.plan_refill().unwrap().is_none());
    assert_eq!(rig.ended(ONLINE).0, PracticeEnd::NothingWritten);
    assert!(rig.waits(ONLINE));
}

#[test]
fn a_word_with_nothing_gives_way_while_its_batch_is_written_and_a_failed_batchs_words_can_be_asked_for_again(
) {
    let rig = Rig::learnt(&["pan", "gato"]);
    rig.pool(recognize("c1", "pan"));
    let plan = rig.plan();
    rig.core.abandon_refill(&plan.id, "No connection.");
    let step = rig.served(ONLINE);
    assert_eq!(step.challenge.id(), "c1");
    assert!(step.refill);
    let failure = Some("No connection.".to_owned());
    assert_eq!(rig.ended(ONLINE), (PracticeEnd::WriteFailed, failure));
    assert!(rig.waits(ONLINE));
    let again = rig.plan().request.wants;
    assert!(again.iter().any(|want| want.item.id == "gato"));
}

/// The window can die with a batch out, leaving nobody to settle it.
#[test]
fn a_plan_nobody_settled_is_replaced() {
    let rig = Rig::learnt(&["pan"]);
    let lost = rig.plan();
    let plan = rig.plan();
    rig.core.abandon_refill(&lost.id, "late");
    let batch = [Challenge::from_value(recognize("c1", "pan")).unwrap()];
    assert_eq!(rig.core.store_refill(&plan.id, &batch).unwrap(), 1);
}

#[test]
fn a_plan_that_cannot_be_stored_ends_practice_instead_of_looping() {
    let rig = Rig::learnt(&["pan"]);
    rig.core.query("DROP TABLE objects", &[]).unwrap();
    assert!(rig.core.plan_refill().is_err());
    assert_eq!(rig.ended(ONLINE).0, PracticeEnd::WriteFailed);
}

#[test]
fn a_batch_outlives_its_session_but_not_its_library() {
    let batch = [Challenge::from_value(recognize("c1", "pan")).unwrap()];
    let rig = Rig::learnt(&["pan"]);
    let plan = rig.plan();
    rig.start();
    assert_eq!(rig.core.store_refill(&plan.id, &batch).unwrap(), 1);
    let plan = rig.plan();
    rig.core.create_profile(&profile("French")).unwrap();
    assert_eq!(rig.core.store_refill(&plan.id, &batch).unwrap(), 0);
    assert_eq!(rig.count("challenges"), 0.0);
}

/// The model is never asked for a cue-cloze: the core cuts it from the
/// learner's own video and stores it as it plans, and the clip plays that cue.
#[test]
fn a_cue_is_built_locally_and_heard_in_its_clip() {
    let words = ["gato", "casa", "pan", "agua", "mesa", "perro"];
    let mut built = false;
    for seed in 0..30 {
        let rig = Rig::learnt(&words);
        let text: ReadingText = serde_json::from_value(json!({ "id": "t", "title": "Episode",
            "source": "imported", "createdAt": NOW, "media": [{ "kind": "youtube", "videoId": "v" }],
            "segments": [{ "text": "Mi perro come mucho por la tarde.", "start": 1000, "end": 3000 }] }))
        .unwrap();
        rig.core.add_text(&text).unwrap();
        rig.core
            .start_practice(PracticeDevice::default(), Some(seed));
        for _ in 0..3 {
            let Some(plan) = rig.core.plan_refill().unwrap() else {
                break;
            };
            let wants = &plan.request.wants;
            assert!(wants.iter().all(|want| !want.kind.kind.is_local()));
            let added = rig.core.store_refill(&plan.id, &[]).unwrap();
            assert_eq!(added as f64, rig.count("challenges"));
        }
        if rig.count("challenges") == 0.0 {
            continue;
        }
        built = true;
        let step = rig.served(OFFLINE);
        let Challenge::CueCloze(row) = &step.challenge else {
            panic!("{step:?}")
        };
        assert_eq!(row.sentence, "Mi ___ come mucho por la tarde.");
        rig.core.skip_challenge().unwrap();
        let clip = rig.core.practice_clip().unwrap().expect("the cue itself");
        assert_eq!((clip.video_id.as_str(), clip.start), ("v", 1000.0));
        break;
    }
    assert!(built);
}

#[test]
fn the_summary_tells_new_words_from_strengthened_ones() {
    let rig = Rig::learnt(&["pan", "gato"]);
    rig.core.review_card("read:pan", 3.0, 0.0).unwrap();
    rig.pool(recognize("c1", "pan"));
    rig.pool(recognize("c2", "gato"));
    for index in [0, 1] {
        rig.served(OFFLINE);
        rig.core.answer_challenge(&choose(index)).unwrap();
    }
    let summary = rig.core.practice_summary().unwrap();
    assert_eq!((summary.answered, summary.accepted), (2, 1));
    assert_eq!((summary.strengthened, summary.streak), (1, 1));
    assert_eq!(summary.new_words.len(), 1);
    assert_eq!(summary.new_words[0].term, "gato");
}
