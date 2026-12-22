//! Adding words, what a generated text is written from, and conversations as
//! the core stores them.

use std::cell::Cell;
use std::rc::Rc;

use serde_json::{json, Value};

use sapling_challenges::brief::ReadingStyle;
use sapling_challenges::vocabulary::NewWord;
use sapling_db::Core;
use sapling_domain::types::{ConversationExchange, Profile};
use sapling_domain::Utc;
use sapling_store::rusqlite_sql::RusqliteSql;

const DAY: f64 = 86_400_000.0;
const NOW: f64 = 1_710_000_000_000.0;

struct Rig {
    core: Core,
    clock: Rc<Cell<f64>>,
}

fn rig() -> Rig {
    let clock = Rc::new(Cell::new(NOW));
    let (now, next) = (Rc::clone(&clock), Cell::new(0));
    let core = Core::open(
        Box::new(RusqliteSql::in_memory().unwrap()),
        "dev",
        move || now.get(),
        move || {
            next.set(next.get() + 1);
            format!("e{}", next.get())
        },
        Utc,
    )
    .unwrap();
    let profile: Profile = serde_json::from_value(json!({
        "nativeLanguage": "English", "targetLanguage": "Spanish", "level": "beginner",
        "interests": [], "model": "m", "createdAt": 1, "about": " A cook. "
    }))
    .unwrap();
    core.save_profile(&profile).unwrap();
    Rig { core, clock }
}

fn words(list: Value) -> Vec<NewWord> {
    serde_json::from_value(list).unwrap()
}

impl Rig {
    fn add(&self, term: &str) -> String {
        let word = words(json!([{ "term": term, "meaning": format!("meaning of {term}") }]));
        self.core.add_words(&word).unwrap();
        let items = self.core.get_all_items().unwrap();
        items.into_iter().find(|i| i.term == term).unwrap().id
    }

    fn review(&self, id: &str, grade: f64) {
        self.core
            .review_card(&format!("read:{id}"), grade, 0.0)
            .unwrap();
    }

    fn events(&self) -> usize {
        self.core.query("SELECT id FROM events", &[]).unwrap().len()
    }
}

#[test]
fn words_are_added_once_per_card_and_a_batch_adds_all_or_nothing() {
    let rig = rig();
    let added = rig
        .core
        .add_words(&words(json!([
            { "term": " Hola ", "meaning": " hi ", "notes": " " },
            { "term": "HOLA", "meaning": "again" },
            { "term": "长", "meaning": "long", "romanization": "cháng" },
            { "term": "长", "meaning": "to grow", "romanization": "zhǎng" },
            { "term": "长", "meaning": "bare" },
        ])))
        .unwrap();
    assert_eq!(added.added, ["Hola", "长", "长"]);
    assert_eq!(added.skipped, ["HOLA", "长"]);
    assert_eq!(
        added.summary,
        "Added 3 words: Hola, 长, 长; skipped 2 already in the list"
    );
    let hola = rig.core.get_all_items().unwrap().remove(0);
    assert_eq!((hola.meaning.as_str(), hola.notes), ("hi", None));
    assert_eq!(hola.introduced_at, NOW);

    let before = rig.events();
    let again = rig
        .core
        .add_words(&words(json!([{ "term": "hola", "meaning": "x" }])))
        .unwrap();
    assert_eq!(again.summary, "Nothing added: 1 word already in the list");
    let broken = json!([{ "term": "gato", "meaning": "cat" }, { "term": "x", "meaning": " " }]);
    assert!(rig.core.add_words(&words(broken)).is_err());
    assert!(rig.core.add_words(&[]).is_err());
    assert_eq!(rig.events(), before);
}

#[test]
fn a_legacy_grammar_point_is_a_word_and_leaves_as_it_came() {
    let rig = rig();
    let payload = json!({
        "id": "g1", "kind": "grammar", "term": "aunque", "meaning": "although", "introducedAt": 1
    });
    let file = json!({
        "version": 4,
        "exportedAt": NOW,
        "events": [{ "id": "legacy", "type": "itemAdded", "at": 1, "device": "old", "payload": payload }]
    });
    rig.core.import_data(&file.to_string()).unwrap();
    let item = rig.core.get_item("g1").unwrap().unwrap();
    assert_eq!(item.term, "aunque");
    assert!(item.cards.is_some());

    rig.add("pan");
    let kinds: Vec<_> = rig
        .core
        .query(
            "SELECT json_extract(payload, '$.kind') AS kind FROM events
             WHERE type = 'itemAdded' ORDER BY at",
            &[],
        )
        .unwrap()
        .iter()
        .map(|row| row.text("kind").unwrap().to_owned())
        .collect();
    assert_eq!(kinds, ["grammar", "vocab"]);
}

#[test]
fn the_learner_is_the_profile_and_the_library_size() {
    let rig = rig();
    rig.add("pan");
    let learner = rig.core.learner().unwrap().unwrap();
    assert_eq!(learner.word_count, 1);
    assert_eq!(learner.profile.about.as_deref(), Some("A cook."));
}

#[test]
fn a_text_uses_every_word_and_asks_for_the_most_overdue() {
    let rig = rig();
    assert_eq!(
        rig.core
            .text_brief(ReadingStyle::Standard)
            .unwrap()
            .unwrap()
            .focus,
        []
    );
    let (soon, late) = (rig.add("soon"), rig.add("late"));
    rig.review(&late, 1.0);
    rig.review(&soon, 4.0);
    rig.add("fresh");
    rig.core.mark_word("marked", true).unwrap();
    rig.clock.set(NOW + DAY);
    let brief = rig
        .core
        .text_brief(ReadingStyle::Standard)
        .unwrap()
        .unwrap();
    let focus: Vec<&str> = brief.focus.iter().map(|w| w.term.as_str()).collect();
    assert_eq!(focus, ["late", "fresh", "soon"]);
    let mut vocabulary = brief.vocabulary;
    vocabulary.sort();
    assert_eq!(vocabulary, ["fresh", "late", "marked", "soon"]);
}

#[test]
fn a_micro_story_keeps_to_known_words_strongest_first_and_asks_for_the_weakest() {
    let rig = rig();
    let strong = rig.add("strong");
    rig.review(&strong, 4.0);
    let weak = rig.add("weak");
    rig.review(&weak, 1.0);
    rig.add("unseen");
    let story = || {
        rig.core
            .text_brief(ReadingStyle::MicroStory)
            .unwrap()
            .unwrap()
    };
    let small = story();
    assert_eq!(small.known_count, 2);
    assert_eq!(small.vocabulary, ["strong", "weak", "unseen"]);
    let focus: Vec<&str> = small.focus.iter().map(|w| w.term.as_str()).collect();
    assert_eq!(focus, ["weak", "strong", "unseen"]);

    for i in 0..18 {
        rig.core.mark_word(&format!("known{i}"), true).unwrap();
    }
    let grown = story();
    assert_eq!(grown.known_count, 20);
    assert!(!grown.vocabulary.contains(&"unseen".to_owned()));

    for i in 0..6 {
        let id = rig.add(&format!("extra{i}"));
        rig.review(&id, 3.0);
    }
    assert_eq!(story().focus.len(), 4);
}

fn scene(opener: Value) -> sapling_domain::types::ConversationScenario {
    let mut scene = json!({
        "setting": "s", "teacherRole": "t", "learnerRole": "l", "firstSpeaker": "learner"
    });
    if !opener.is_null() {
        scene["firstSpeaker"] = json!("teacher");
        scene["opener"] = json!({ "text": opener });
        scene["openerTranslation"] = json!("Hi!");
    }
    serde_json::from_value(scene).unwrap()
}

#[test]
fn a_scene_is_stored_with_its_opener_and_exchanges_follow_the_latest() {
    let rig = rig();
    let id = rig
        .core
        .start_conversation(scene(json!("¡Hola!")), Some("food".into()))
        .unwrap();
    let say = |text: &str| -> ConversationExchange {
        rig.core
            .add_exchange(
                &id,
                serde_json::from_value(json!({ "role": "learner", "text": text })).unwrap(),
                serde_json::from_value(
                    json!({ "role": "teacher", "reply": { "text": "ok" }, "actions": [] }),
                )
                .unwrap(),
            )
            .unwrap()
    };
    assert_eq!(say("uno").index, 1.0);
    assert_eq!(say("dos").index, 2.0);
    let stored = rig.core.get_conversation(&id).unwrap().unwrap();
    assert_eq!(stored.conversation.topic.as_deref(), Some("food"));
    assert_eq!(stored.exchanges[0].learner, None);
    assert_eq!(
        stored.exchanges[0].teacher.translation.as_deref(),
        Some("Hi!")
    );
    assert_eq!(stored.exchanges.len(), 3);

    let silent = rig
        .core
        .start_conversation(scene(Value::Null), None)
        .unwrap();
    assert!(rig
        .core
        .get_conversation(&silent)
        .unwrap()
        .unwrap()
        .exchanges
        .is_empty());
    rig.core.delete_conversation(&id).unwrap();
    let learner = serde_json::from_value(json!({ "role": "learner", "text": "x" })).unwrap();
    let teacher = serde_json::from_value(
        json!({ "role": "teacher", "reply": { "text": "ok" }, "actions": [] }),
    )
    .unwrap();
    assert!(rig.core.add_exchange(&id, learner, teacher).is_err());
}
