//! Cards (`docs/cards.md`): one template on one subject, each with its own
//! memory. The templates are a registry, one module each; this module is the
//! generic half — the card id, the settings, the memory view a read attaches.
//! How a card folds and which cards a deck serves is `sapling-db`'s `cards.rs`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::types::absent_or;
use crate::writing::single_han;

mod listen;
mod read;
mod recall;
pub mod write;

/// Every template, one per module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Template {
    Read,
    Recall,
    Listen,
    Write,
}

/// What a template's cards are about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Subject {
    Word,
    Character,
}

/// The Review tab's two decks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Deck {
    Words,
    Writing,
}

/// One thing a face shows; TypeScript draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Face {
    Term,
    Reading,
    Meaning,
    Notes,
    Audio,
    /// A subtitle cue from an imported video holding the word, with its recording.
    /// On a front it is the cue's line alone, the word marked; the back adds the
    /// recording and the line's reading. Only `read` has it on the front: on
    /// `recall` or `listen` the line would hold the answer.
    Context,
}

/// When a template's card enters, by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Entry {
    /// As soon as its word is added.
    Added,
    /// Once the word's `read` card is this many days stable.
    ReadStability(f64),
    /// Once some word holding the character is this many days stable on `read`.
    AnyWordReadStability(f64),
}

/// Who grades a review.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GradedBy {
    /// Again/Hard/Good/Easy, pressed.
    Learner,
    /// `grade_of` over the review's facts.
    Facts,
}

/// One template: everything the core needs to know about its cards.
#[derive(Debug, Clone, Copy)]
pub struct TemplateSpec {
    pub template: Template,
    pub subject: Subject,
    pub deck: Deck,
    pub entry: Entry,
    pub retention: f64,
    pub new_per_day: u32,
    pub graded_by: GradedBy,
    pub front: &'static [Face],
    pub back: &'static [Face],
}

impl Template {
    pub const ALL: [Template; 4] = [
        Template::Read,
        Template::Recall,
        Template::Listen,
        Template::Write,
    ];

    /// The word templates, in the order a word's cards are shown.
    pub const WORD: [Template; 3] = [Template::Read, Template::Recall, Template::Listen];

    pub fn spec(self) -> &'static TemplateSpec {
        match self {
            Template::Read => &read::SPEC,
            Template::Recall => &recall::SPEC,
            Template::Listen => &listen::SPEC,
            Template::Write => &write::SPEC,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Template::Read => "read",
            Template::Recall => "recall",
            Template::Listen => "listen",
            Template::Write => "write",
        }
    }

    pub fn from_name(name: &str) -> Option<Template> {
        Template::ALL.into_iter().find(|t| t.as_str() == name)
    }

    pub fn deck(self) -> Deck {
        self.spec().deck
    }
}

impl Deck {
    pub fn as_str(self) -> &'static str {
        match self {
            Deck::Words => "words",
            Deck::Writing => "writing",
        }
    }

    pub fn templates(self) -> Vec<Template> {
        Template::ALL
            .into_iter()
            .filter(|t| t.deck() == self)
            .collect()
    }
}

/// A card's id, `{template}:{subject}`: `read:<itemId>`, `write:<character>`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CardId {
    pub template: Template,
    pub subject: String,
}

impl CardId {
    pub fn new(template: Template, subject: &str) -> CardId {
        CardId {
            template,
            subject: subject.to_owned(),
        }
    }

    /// `None` for a template that does not exist, an empty subject, or a
    /// character card that is not one Han character.
    pub fn parse(id: &str) -> Option<CardId> {
        let (template, subject) = id.split_once(':')?;
        let template = Template::from_name(template)?;
        let valid = match template.spec().subject {
            Subject::Word => !subject.is_empty(),
            Subject::Character => single_han(subject).is_some(),
        };
        valid.then(|| CardId::new(template, subject))
    }

    pub fn id(&self) -> String {
        format!("{}:{}", self.template.as_str(), self.subject)
    }
}

/// A learner's say over one card, beside its template's rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CardStatus {
    /// The rule decides.
    #[default]
    Auto,
    /// Entered now, whatever the rule says.
    Active,
    /// Never shown.
    Suspended,
}

impl CardStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            CardStatus::Auto => "auto",
            CardStatus::Active => "active",
            CardStatus::Suspended => "suspended",
        }
    }

    pub fn from_name(name: &str) -> Option<CardStatus> {
        [CardStatus::Auto, CardStatus::Active, CardStatus::Suspended]
            .into_iter()
            .find(|s| s.as_str() == name)
    }
}

/// `sapling-srs`' card states, by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CardState {
    New,
    Learning,
    Review,
    Relearning,
}

impl CardState {
    pub fn of(state: i64) -> CardState {
        match state {
            sapling_srs::LEARNING => CardState::Learning,
            sapling_srs::REVIEW => CardState::Review,
            sapling_srs::RELEARNING => CardState::Relearning,
            _ => CardState::New,
        }
    }
}

/// Lapses at which a card is flagged a leech. The flag suspends nothing.
pub const LEECH_LAPSES: f64 = 8.0;

/// One card's memory as of a read: everything derived by the core.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CardMemory {
    pub state: CardState,
    /// When the card is next owed; absent before its first review.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub due: Option<f64>,
    pub retrievability: f64,
    /// Days, 0 before the first review.
    pub stability: f64,
    /// Display only.
    pub strength: f64,
    pub reviews: f64,
    pub lapses: f64,
    pub status: CardStatus,
    /// May be shown: reviewed, set active, or its rule holds — and not suspended.
    pub entered: bool,
    pub leech: bool,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub last_review: Option<f64>,
}

impl CardMemory {
    pub fn reviewed(&self) -> bool {
        self.reviews > 0.0
    }
}

/// A word's cards, as every read that hands out a word attaches them.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WordCards {
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub read: Option<CardMemory>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub recall: Option<CardMemory>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub listen: Option<CardMemory>,
    /// The newest review of any of the word's cards today, absent if none:
    /// what practice orders by.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub reviewed_today: Option<f64>,
}

impl WordCards {
    pub fn get(&self, template: Template) -> Option<&CardMemory> {
        match template {
            Template::Read => self.read.as_ref(),
            Template::Recall => self.recall.as_ref(),
            Template::Listen => self.listen.as_ref(),
            Template::Write => None,
        }
    }

    pub fn set(&mut self, template: Template, memory: CardMemory) {
        match template {
            Template::Read => self.read = Some(memory),
            Template::Recall => self.recall = Some(memory),
            Template::Listen => self.listen = Some(memory),
            Template::Write => {}
        }
    }
}

/* ---- Settings ----------------------------------------------------------- */

/// `"off"`: the template's rule never enters a card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Off {
    Off,
}

/// A template's entry threshold in days of `read` stability, or off. `read`
/// itself enters on adding, so only off means anything there.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(untagged)]
pub enum EntrySetting {
    Days(f64),
    Off(Off),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TemplateSettings {
    pub entry: EntrySetting,
    pub retention: f64,
}

/// The order a deck serves its owed review cards in. Learning steps come
/// first whatever it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ReviewOrder {
    /// Lowest current retrievability first: the card nearest forgetting.
    #[default]
    Weakest,
    /// Highest current retrievability first: the cards a backlog can still
    /// save cheaply, before they slip too.
    Strongest,
    /// Earliest due first.
    Due,
}

/// A deck's limits and order. `newPerDay` is required, as it always was, so
/// every stored payload parses; the rest are optional and absent is the
/// default — no review cap, weakest first.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DeckSettings {
    pub new_per_day: f64,
    /// Review-state cards served a day; absent is no cap.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub reviews_per_day: Option<f64>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub review_order: Option<ReviewOrder>,
}

/// Per template; a template left out is at its defaults.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TemplateSettingsMap {
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub read: Option<TemplateSettings>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub recall: Option<TemplateSettings>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub listen: Option<TemplateSettings>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub write: Option<TemplateSettings>,
}

/// Per deck; a deck left out is at its defaults.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DeckSettingsMap {
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub words: Option<DeckSettings>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub writing: Option<DeckSettings>,
}

/// `reviewSettingsSet`'s payload and what `getReviewSettings` answers: the
/// whole object, last writer wins.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[ts(rename = "ReviewSettings")]
#[serde(rename_all = "camelCase")]
pub struct ReviewSettings {
    #[serde(default)]
    pub templates: TemplateSettingsMap,
    #[serde(default)]
    pub decks: DeckSettingsMap,
}

impl ReviewSettings {
    /// Every template and deck present, at its default where unset. The
    /// Words deck's order is filled in too, so the settings page sees it; its
    /// review cap stays absent, since no cap is the default. Writing has
    /// neither: its queue keeps weakest first and no cap.
    pub fn filled(&self) -> ReviewSettings {
        let mut out = self.clone();
        for template in Template::ALL {
            let at = out.template_slot(template);
            if at.is_none() {
                let spec = template.spec();
                *at = Some(TemplateSettings {
                    entry: match spec.entry {
                        Entry::Added => EntrySetting::Days(0.0),
                        Entry::ReadStability(days) | Entry::AnyWordReadStability(days) => {
                            EntrySetting::Days(days)
                        }
                    },
                    retention: spec.retention,
                });
            }
        }
        for deck in [Deck::Words, Deck::Writing] {
            let at = match deck {
                Deck::Words => &mut out.decks.words,
                Deck::Writing => &mut out.decks.writing,
            };
            if at.is_none() {
                let new_per_day = deck.templates().first().map_or(0, |t| t.spec().new_per_day);
                *at = Some(DeckSettings {
                    new_per_day: f64::from(new_per_day),
                    reviews_per_day: None,
                    review_order: None,
                });
            }
            if let (Deck::Words, Some(d)) = (deck, at) {
                d.review_order.get_or_insert_default();
            }
        }
        out
    }

    fn deck(&self, deck: Deck) -> Option<DeckSettings> {
        match deck {
            Deck::Words => self.decks.words,
            Deck::Writing => self.decks.writing,
        }
    }

    fn template_slot(&mut self, template: Template) -> &mut Option<TemplateSettings> {
        match template {
            Template::Read => &mut self.templates.read,
            Template::Recall => &mut self.templates.recall,
            Template::Listen => &mut self.templates.listen,
            Template::Write => &mut self.templates.write,
        }
    }

    pub fn template(&self, template: Template) -> TemplateSettings {
        let mut filled = self.filled();
        filled.template_slot(template).expect("filled")
    }

    /// The template's entry rule under these settings, or `None` when off.
    pub fn entry(&self, template: Template) -> Option<Entry> {
        match (self.template(template).entry, template.spec().entry) {
            (EntrySetting::Off(_), _) => None,
            (_, Entry::Added) => Some(Entry::Added),
            (EntrySetting::Days(days), Entry::ReadStability(_)) => Some(Entry::ReadStability(days)),
            (EntrySetting::Days(days), Entry::AnyWordReadStability(_)) => {
                Some(Entry::AnyWordReadStability(days))
            }
        }
    }

    /// Desired retention, kept within what FSRS accepts.
    pub fn retention(&self, template: Template) -> f64 {
        self.template(template).retention.clamp(0.7, 0.99)
    }

    pub fn new_per_day(&self, deck: Deck) -> u32 {
        self.filled()
            .deck(deck)
            .map_or(0, |d| d.new_per_day.max(0.0) as u32)
    }

    /// Review-state cards the deck serves a day, or `None` for no cap.
    pub fn reviews_per_day(&self, deck: Deck) -> Option<u32> {
        self.deck(deck)
            .and_then(|d| d.reviews_per_day)
            .map(|n| n.max(0.0) as u32)
    }

    pub fn review_order(&self, deck: Deck) -> ReviewOrder {
        self.deck(deck)
            .and_then(|d| d.review_order)
            .unwrap_or_default()
    }

    /// Numbers a payload may carry: finite, entry days not negative,
    /// retention a probability, limits finite and not negative.
    pub fn is_valid(&self) -> bool {
        let templates = [
            &self.templates.read,
            &self.templates.recall,
            &self.templates.listen,
            &self.templates.write,
        ];
        let decks = [&self.decks.words, &self.decks.writing];
        templates.iter().flat_map(|t| t.iter()).all(|t| {
            let entry = match t.entry {
                EntrySetting::Days(days) => days.is_finite() && days >= 0.0,
                EntrySetting::Off(_) => true,
            };
            entry && t.retention > 0.0 && t.retention < 1.0
        }) && decks.iter().flat_map(|d| d.iter()).all(|d| {
            let limit = |n: f64| n.is_finite() && n >= 0.0;
            limit(d.new_per_day) && d.reviews_per_day.is_none_or(limit)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_card_id_is_a_known_template_and_a_valid_subject() {
        assert_eq!(
            CardId::parse("read:abc"),
            Some(CardId::new(Template::Read, "abc"))
        );
        assert_eq!(
            CardId::parse("recall:a:b").map(|c| c.subject),
            Some("a:b".into())
        );
        assert_eq!(
            CardId::parse("write:学").map(|c| c.template),
            Some(Template::Write)
        );
        assert!(CardId::parse("write:学生").is_none());
        assert!(CardId::parse("speak:abc").is_none());
        assert!(CardId::parse("read:").is_none());
        assert!(CardId::parse("read").is_none());
        assert_eq!(CardId::new(Template::Listen, "x").id(), "listen:x");
    }

    #[test]
    fn settings_fill_in_defaults_and_read_entry_off_as_off() {
        let empty = ReviewSettings::default();
        assert_eq!(
            empty.entry(Template::Recall),
            Some(Entry::ReadStability(7.0))
        );
        assert_eq!(
            empty.entry(Template::Listen),
            Some(Entry::ReadStability(3.0))
        );
        assert_eq!(empty.entry(Template::Read), Some(Entry::Added));
        assert_eq!(empty.new_per_day(Deck::Words), 20);
        assert_eq!(empty.new_per_day(Deck::Writing), 5);
        assert_eq!(empty.retention(Template::Read), 0.9);

        let set: ReviewSettings = serde_json::from_value(json!({
            "templates": { "recall": { "entry": "off", "retention": 0.85 },
                           "listen": { "entry": 1, "retention": 0.9 } },
            "decks": { "words": { "newPerDay": 5 } }
        }))
        .unwrap();
        assert_eq!(set.entry(Template::Recall), None);
        assert_eq!(set.retention(Template::Recall), 0.85);
        assert_eq!(set.entry(Template::Listen), Some(Entry::ReadStability(1.0)));
        assert_eq!(set.new_per_day(Deck::Words), 5);
        assert_eq!(set.new_per_day(Deck::Writing), 5);
        assert!(set.is_valid());
        assert_eq!(
            serde_json::to_value(&set).unwrap()["templates"]["recall"]["entry"],
            json!("off")
        );
    }

    #[test]
    fn a_deck_has_no_review_cap_and_serves_the_weakest_first_by_default() {
        let empty = ReviewSettings::default();
        assert_eq!(empty.reviews_per_day(Deck::Words), None);
        assert_eq!(empty.review_order(Deck::Words), ReviewOrder::Weakest);
        let filled = empty.filled();
        let words = filled.decks.words.unwrap();
        assert_eq!(words.reviews_per_day, None, "no cap stays absent");
        assert_eq!(words.review_order, Some(ReviewOrder::Weakest));
        assert_eq!(
            filled.decks.writing.unwrap().review_order,
            None,
            "Writing has no order to set"
        );

        // A deck that names only its new limit — every payload before these
        // fields — keeps the defaults, and filling it names the order.
        let old: ReviewSettings =
            serde_json::from_value(json!({ "decks": { "words": { "newPerDay": 5 } } })).unwrap();
        assert_eq!(old.reviews_per_day(Deck::Words), None);
        assert_eq!(old.review_order(Deck::Words), ReviewOrder::Weakest);
        assert_eq!(
            old.filled().decks.words.unwrap().review_order,
            Some(ReviewOrder::Weakest)
        );
        assert_eq!(old.filled().decks.words.unwrap().new_per_day, 5.0);
    }

    #[test]
    fn a_review_cap_and_order_round_trip_and_are_checked() {
        let raw = json!({ "decks": { "words": {
            "newPerDay": 10, "reviewsPerDay": 50, "reviewOrder": "strongest"
        } } });
        let set: ReviewSettings = serde_json::from_value(raw.clone()).unwrap();
        assert_eq!(set.reviews_per_day(Deck::Words), Some(50));
        assert_eq!(set.review_order(Deck::Words), ReviewOrder::Strongest);
        assert_eq!(set.reviews_per_day(Deck::Writing), None);
        assert!(set.is_valid());
        let back: ReviewSettings =
            serde_json::from_value(serde_json::to_value(&set).unwrap()).unwrap();
        assert_eq!(back, set);
        assert_eq!(
            serde_json::to_value(&set).unwrap()["decks"]["words"]["reviewOrder"],
            json!("strongest")
        );
        let plain = serde_json::to_value(ReviewSettings::default().filled()).unwrap();
        assert!(
            plain["decks"]["words"].get("reviewsPerDay").is_none(),
            "no cap is omitted, never null"
        );

        let due: ReviewSettings = serde_json::from_value(
            json!({ "decks": { "words": { "newPerDay": 0, "reviewsPerDay": 0, "reviewOrder": "due" } } }),
        )
        .unwrap();
        assert_eq!(due.review_order(Deck::Words), ReviewOrder::Due);
        assert_eq!(due.reviews_per_day(Deck::Words), Some(0));
        assert!(due.is_valid(), "a cap of zero is a cap");

        let negative: ReviewSettings = serde_json::from_value(
            json!({ "decks": { "words": { "newPerDay": 1, "reviewsPerDay": -1 } } }),
        )
        .unwrap();
        assert!(!negative.is_valid());
        let infinite = ReviewSettings {
            decks: DeckSettingsMap {
                words: Some(DeckSettings {
                    new_per_day: 1.0,
                    reviews_per_day: Some(f64::INFINITY),
                    review_order: None,
                }),
                writing: None,
            },
            ..ReviewSettings::default()
        };
        assert!(!infinite.is_valid());

        assert!(serde_json::from_value::<ReviewSettings>(
            json!({ "decks": { "words": { "newPerDay": 1, "reviewOrder": "random" } } })
        )
        .is_err());
        assert!(
            serde_json::from_value::<ReviewSettings>(
                json!({ "decks": { "words": { "newPerDay": 1, "reviewsPerDay": null } } })
            )
            .is_err(),
            "absent, never null"
        );
    }
}
