//! Cards (`docs/cards.md`): one template on one subject, each with its own
//! memory. The card id, the settings and the memory view; each template is a
//! module.

use sapling_srs::Grade;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::types::absent_or;
use crate::writing::single_han;

mod build;
mod listen;
mod read;
mod recall;
mod script;
pub mod write;

use write::Written;

/// Every template, one per module.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Template {
    Read,
    Script,
    Recall,
    Listen,
    Build,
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
    /// A subtitle cue holding the word, with its recording. On a front it is
    /// the line alone, the word marked. Only `read` and `script` have it there:
    /// elsewhere the line would hold the answer.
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

names!(Template { Read => "read", Script => "script", Recall => "recall", Listen => "listen", Build => "build", Write => "write" });

impl Template {
    /// The word templates, in the order a word's cards are shown.
    pub const WORD: [Template; 4] = [
        Template::Read,
        Template::Script,
        Template::Recall,
        Template::Listen,
    ];

    pub fn spec(self) -> &'static TemplateSpec {
        match self {
            Template::Read => &read::SPEC,
            Template::Script => &script::SPEC,
            Template::Recall => &recall::SPEC,
            Template::Listen => &listen::SPEC,
            Template::Build => &build::SPEC,
            Template::Write => &write::SPEC,
        }
    }

    pub fn deck(self) -> Deck {
        self.spec().deck
    }

    pub fn is_of_word(self) -> bool {
        self.spec().subject == Subject::Word
    }

    /// The grade and the next ladder level that a character card's facts come
    /// to, `None` for a word card.
    pub fn graded(self, w: Written) -> Option<(Grade, u8)> {
        match self {
            Template::Build => Some((build::grade_of(w), build::next_level(w))),
            Template::Write => Some((write::grade_of(w), write::next_level(w))),
            _ => None,
        }
    }
}

names!(Deck { Words => "words", Writing => "writing" });

impl Deck {
    pub fn templates(self) -> Vec<Template> {
        Template::ALL
            .into_iter()
            .filter(|t| t.deck() == self)
            .collect()
    }
}

/// A card's id, `{template}:{subject}`: `read:<itemId>`, `build:<character>`.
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

names!(CardStatus { Auto => "auto", Active => "active", Suspended => "suspended" });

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
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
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
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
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
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub read: Option<CardMemory>,
    /// Absent for a word with no reading to hide.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub script: Option<CardMemory>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub recall: Option<CardMemory>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub listen: Option<CardMemory>,
    /// The newest review of any of the word's cards today, absent if none:
    /// what practice orders by.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reviewed_today: Option<f64>,
}

impl WordCards {
    pub fn get(&self, template: Template) -> Option<&CardMemory> {
        match template {
            Template::Read => self.read.as_ref(),
            Template::Script => self.script.as_ref(),
            Template::Recall => self.recall.as_ref(),
            Template::Listen => self.listen.as_ref(),
            Template::Build | Template::Write => None,
        }
    }

    pub fn set(&mut self, template: Template, memory: CardMemory) {
        match template {
            Template::Read => self.read = Some(memory),
            Template::Script => self.script = Some(memory),
            Template::Recall => self.recall = Some(memory),
            Template::Listen => self.listen = Some(memory),
            Template::Build | Template::Write => {}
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

/// A deck's limits and order. Absent is no review cap, weakest first.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DeckSettings {
    pub new_per_day: f64,
    /// Review-state cards served a day; absent is no cap.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reviews_per_day: Option<f64>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub review_order: Option<ReviewOrder>,
    /// Writing only: `write` cards are served beside `build`. Absent is not.
    /// Off keeps their history.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub strokes: Option<bool>,
}

/// Per template; a template left out is at its defaults.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TemplateSettingsMap {
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub read: Option<TemplateSettings>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub script: Option<TemplateSettings>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub recall: Option<TemplateSettings>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub listen: Option<TemplateSettings>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub build: Option<TemplateSettings>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub write: Option<TemplateSettings>,
}

/// Per deck; a deck left out is at its defaults.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DeckSettingsMap {
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub words: Option<DeckSettings>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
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

impl TemplateSettings {
    fn default_of(template: Template) -> TemplateSettings {
        let spec = template.spec();
        let days = match spec.entry {
            Entry::Added => 0.0,
            Entry::ReadStability(days) | Entry::AnyWordReadStability(days) => days,
        };
        TemplateSettings {
            entry: EntrySetting::Days(days),
            retention: spec.retention,
        }
    }
}

impl DeckSettings {
    fn default_of(deck: Deck) -> DeckSettings {
        let new_per_day = deck.templates().first().map_or(0, |t| t.spec().new_per_day);
        DeckSettings {
            new_per_day: f64::from(new_per_day),
            reviews_per_day: None,
            review_order: None,
            strokes: None,
        }
    }
}

impl ReviewSettings {
    /// Every template and deck present, at its default where unset. An absent
    /// review cap stays absent, since that is the default.
    pub fn filled(&self) -> ReviewSettings {
        let template = |template| Some(self.template(template));
        let words = self.deck(Deck::Words);
        ReviewSettings {
            templates: TemplateSettingsMap {
                read: template(Template::Read),
                script: template(Template::Script),
                recall: template(Template::Recall),
                listen: template(Template::Listen),
                build: template(Template::Build),
                write: template(Template::Write),
            },
            decks: DeckSettingsMap {
                words: Some(DeckSettings {
                    review_order: Some(words.review_order.unwrap_or_default()),
                    ..words
                }),
                writing: Some(self.deck(Deck::Writing)),
            },
        }
    }

    fn deck(&self, deck: Deck) -> DeckSettings {
        let held = match deck {
            Deck::Words => self.decks.words,
            Deck::Writing => self.decks.writing,
        };
        held.unwrap_or_else(|| DeckSettings::default_of(deck))
    }

    pub fn template(&self, template: Template) -> TemplateSettings {
        let held = match template {
            Template::Read => self.templates.read,
            Template::Script => self.templates.script,
            Template::Recall => self.templates.recall,
            Template::Listen => self.templates.listen,
            Template::Build => self.templates.build,
            Template::Write => self.templates.write,
        };
        held.unwrap_or_else(|| TemplateSettings::default_of(template))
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
        self.deck(deck).new_per_day.max(0.0) as u32
    }

    /// Review-state cards the deck serves a day, or `None` for no cap.
    pub fn reviews_per_day(&self, deck: Deck) -> Option<u32> {
        self.deck(deck).reviews_per_day.map(|n| n.max(0.0) as u32)
    }

    /// Whether the learner asked for stroke writing beside building.
    pub fn strokes(&self) -> bool {
        self.deck(Deck::Writing).strokes.unwrap_or(false)
    }

    pub fn review_order(&self, deck: Deck) -> ReviewOrder {
        self.deck(deck).review_order.unwrap_or_default()
    }

    /// Numbers a payload may carry: finite, entry days not negative,
    /// retention a probability, limits finite and not negative.
    pub fn is_valid(&self) -> bool {
        let templates = [
            &self.templates.read,
            &self.templates.script,
            &self.templates.recall,
            &self.templates.listen,
            &self.templates.build,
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
        assert!(CardId::parse("build:学生").is_none());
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
                    strokes: None,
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
