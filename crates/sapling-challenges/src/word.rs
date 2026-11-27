//! The part of a `KnowledgeItem` the challenge layer reads — its cards'
//! memory, `docs/cards.md` — and the two facts
//! about a word that are *display*, never difficulty: how far along it looks
//! (the home page's garden and the reader's colours) and how likely the reader
//! is to hide its reading. Neither decides what a challenge asks — that is the
//! difficulty model's (`ratings.rs`) — so their cut points live here,
//! read off the strength bar alone.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use sapling_domain::cards::{CardMemory, CardState, CardStatus, Template, WordCards};

use crate::model::tuning;

/// The part of a `KnowledgeItem` the challenge layer reads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Word {
    pub id: String,
    pub term: String,
    pub meaning: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub romanization: Option<String>,
    /// As of the read; absent for a word built by hand, which reads as never
    /// reviewed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cards: Option<WordCards>,
}

impl Word {
    fn card(&self, template: Template) -> Option<&CardMemory> {
        self.cards.as_ref().and_then(|c| c.get(template))
    }

    /// The card practice reads a kind by: its own once reviewed, else `read`.
    fn exercised(&self, template: Template) -> Option<&CardMemory> {
        self.card(template)
            .filter(|c| c.reviewed())
            .or_else(|| self.card(Template::Read).filter(|c| c.reviewed()))
    }

    /// The `read` card's strength bar: display only.
    pub fn strength(&self) -> f64 {
        self.card(Template::Read).map_or(0.0, |c| c.strength)
    }

    /// The `read` card's chance of recall now, 0 before its first review.
    pub fn retrievability(&self) -> f64 {
        self.card(Template::Read).map_or(0.0, |c| c.retrievability)
    }

    /// Learnt in Review: the `read` card has a review. Practice serves no other.
    pub fn is_learnt(&self) -> bool {
        self.card(Template::Read).is_some_and(CardMemory::reviewed)
    }

    /// The newest review of any of the word's cards today.
    pub fn reviewed_today(&self) -> Option<f64> {
        self.cards.as_ref().and_then(|c| c.reviewed_today)
    }

    /// FSRS's chance the word is remembered now, on the card `template`
    /// names (`read` until that one has a review). A word never reviewed reads
    /// the model's new-word memory, as replay does.
    pub fn memory(&self, template: Template) -> f64 {
        match self.exercised(template) {
            Some(card) if card.retrievability > 0.0 => card.retrievability,
            _ => tuning().new_word_memory,
        }
    }

    /// FSRS's stability in days on the same card, what the ratings read a
    /// word by; 0 for a word never reviewed.
    pub fn stability(&self, template: Template) -> f64 {
        self.exercised(template).map_or(0.0, |c| c.stability)
    }

    /// A word learnt in Review whose `read` card stands at these numbers —
    /// for a simulation, which has no store to read cards from.
    pub fn learnt(id: &str, retrievability: f64, stability: f64, strength: f64) -> Word {
        Word {
            id: id.to_owned(),
            term: id.to_owned(),
            meaning: format!("m-{id}"),
            romanization: None,
            cards: Some(WordCards {
                read: Some(reviewed_memory(strength, retrievability, stability)),
                ..WordCards::default()
            }),
        }
    }

    /// A word with nothing to write or grade a challenge about.
    pub fn is_writable(&self) -> bool {
        !crate::text::js_trim(&self.term).is_empty()
            && !crate::text::js_trim(&self.meaning).is_empty()
    }
}

/// A card reviewed once and standing at these numbers.
pub fn reviewed_memory(strength: f64, retrievability: f64, stability: f64) -> CardMemory {
    CardMemory {
        state: CardState::Review,
        due: Some(0.0),
        retrievability,
        stability,
        strength,
        reviews: 1.0,
        lapses: 0.0,
        status: CardStatus::Auto,
        entered: true,
        leech: false,
        last_review: Some(0.0),
    }
}

/// The words by id, built once per question over many challenges.
pub type ById<'a> = HashMap<&'a str, &'a Word>;

pub fn by_id(words: &[Word]) -> ById<'_> {
    words.iter().map(|word| (word.id.as_str(), word)).collect()
}

/// How far along a word looks, in three coarse steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Maturity {
    New,
    Young,
    Solid,
}

/// Where the strength bar reads young (about one good review) and solid
/// (about three). Display cut points — nothing is served by them.
const YOUNG_FROM: f64 = 0.15;
const SOLID_FROM: f64 = 0.45;

pub fn maturity_for_strength(strength: f64) -> Maturity {
    if strength >= SOLID_FROM {
        Maturity::Solid
    } else if strength >= YOUNG_FROM {
        Maturity::Young
    } else {
        Maturity::New
    }
}

/// The reader's ramp: nothing hidden below this strength, everything from
/// the ceiling, linear between. Challenges no longer read it — a challenge's
/// reading is a help level — but a text in the reader still fades per word.
const HIDE_FLOOR: f64 = 0.35;
const HIDE_CEILING: f64 = 0.85;

/// Probability that the reader hides a word's reading at this strength.
pub fn hide_reading_probability(strength: f64) -> f64 {
    ((strength - HIDE_FLOOR) / (HIDE_CEILING - HIDE_FLOOR)).clamp(0.0, 1.0)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub use super::reviewed_memory as memory;

    pub fn word(id: &str, strength: Option<f64>) -> Word {
        Word {
            id: id.into(),
            term: id.into(),
            meaning: format!("meaning of {id}"),
            romanization: None,
            cards: strength.map(|strength| WordCards {
                read: Some(memory(strength, 1.0, 0.0)),
                ..WordCards::default()
            }),
        }
    }

    #[test]
    fn maturity_reads_the_strength_bar_in_three_steps() {
        assert_eq!(maturity_for_strength(0.0), Maturity::New);
        assert_eq!(maturity_for_strength(0.118), Maturity::New);
        assert_eq!(maturity_for_strength(0.32), Maturity::Young);
        assert_eq!(maturity_for_strength(0.698), Maturity::Solid);
        assert_eq!(maturity_for_strength(YOUNG_FROM), Maturity::Young);
        assert_eq!(maturity_for_strength(SOLID_FROM), Maturity::Solid);
    }

    #[test]
    fn the_readers_ramp_is_linear_between_its_floor_and_ceiling() {
        assert_eq!(hide_reading_probability(0.0), 0.0);
        assert_eq!(hide_reading_probability(HIDE_FLOOR), 0.0);
        assert_eq!(hide_reading_probability(HIDE_CEILING), 1.0);
        assert_eq!(hide_reading_probability(2.0), 1.0);
        assert!((hide_reading_probability((HIDE_FLOOR + HIDE_CEILING) / 2.0) - 0.5).abs() < 1e-10);
    }

    #[test]
    fn a_word_never_reviewed_reads_the_new_word_memory_and_no_stability() {
        let fresh = word("w", None);
        assert_eq!(fresh.memory(Template::Read), tuning().new_word_memory);
        assert_eq!(fresh.stability(Template::Read), 0.0);
        assert!(!fresh.is_learnt());
        let mut known = word("w", Some(0.5));
        let read = known.cards.as_mut().unwrap().read.as_mut().unwrap();
        read.retrievability = 0.7;
        read.stability = 12.0;
        assert_eq!(known.memory(Template::Read), 0.7);
        assert_eq!(known.stability(Template::Read), 12.0);
        assert!(known.is_learnt());
    }

    #[test]
    fn a_kind_reads_its_own_card_once_reviewed_and_read_before() {
        let mut w = word("w", Some(0.5));
        w.cards.as_mut().unwrap().read.as_mut().unwrap().stability = 12.0;
        assert_eq!(w.stability(Template::Recall), 12.0, "falls back to read");
        w.cards.as_mut().unwrap().recall = Some(memory(0.1, 0.6, 2.0));
        assert_eq!(w.stability(Template::Recall), 2.0);
        assert_eq!(w.memory(Template::Recall), 0.6);
    }
}
