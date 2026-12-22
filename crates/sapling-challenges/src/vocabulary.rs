//! Which spellings are one card, and how a new word is written down.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use unicode_normalization::UnicodeNormalization;

/// A term as the known-word index keys it: NFC, lowercased, spaces collapsed.
pub fn term_key(value: &str) -> String {
    crate::text::label_key(&value.nfc().collect::<String>())
}

/// A reading as a card key: NFC, lowercased, every space dropped. Tone marks stay.
pub fn reading_key(value: &str) -> String {
    value
        .nfc()
        .flat_map(char::to_lowercase)
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// Two cards that may not both exist: one spelling, and readings that do not
/// tell them apart. A missing reading tells nothing apart.
pub fn same_card(a: (&str, Option<&str>), b: (&str, Option<&str>)) -> bool {
    if term_key(a.0) != term_key(b.0) {
        return false;
    }
    match (a.1, b.1) {
        (Some(x), Some(y)) => reading_key(x) == reading_key(y),
        _ => true,
    }
}

/// The cards taken so far, by [`same_card`]'s rule: each spelling's readings.
#[derive(Default)]
pub struct Taken(HashMap<String, Vec<Option<String>>>);

impl Taken {
    pub fn of<'a>(cards: impl IntoIterator<Item = (&'a str, Option<&'a str>)>) -> Taken {
        let mut taken = Taken::default();
        for (term, reading) in cards {
            taken.claim(term, reading);
        }
        taken
    }

    /// Takes a card; `false` when one like it was taken already.
    pub fn claim(&mut self, term: &str, reading: Option<&str>) -> bool {
        let reading = reading.map(reading_key);
        let readings = self.0.entry(term_key(term)).or_default();
        let free = !readings
            .iter()
            .any(|held| held.is_none() || reading.is_none() || *held == reading);
        readings.push(reading);
        free
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum WordKind {
    Vocab,
    Grammar,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
pub struct NewWord {
    pub term: String,
    pub meaning: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub romanization: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub notes: Option<String>,
    /// Vocabulary unless said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub kind: Option<WordKind>,
}

/// What adding words did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct WordsAdded {
    pub added: Vec<String>,
    /// Already in the library.
    pub skipped: Vec<String>,
    /// One line for the learner.
    pub summary: String,
}

pub fn count_words(n: usize) -> String {
    format!("{n} word{}", if n == 1 { "" } else { "s" })
}

impl WordsAdded {
    pub fn new(added: Vec<String>, skipped: Vec<String>) -> WordsAdded {
        let summary = match (added.len(), skipped.len()) {
            (0, n) => format!("Nothing added: {} already in the list", count_words(n)),
            (n, 0) => format!("Added {}: {}", count_words(n), added.join(", ")),
            (n, there) => format!(
                "Added {}: {}; skipped {there} already in the list",
                count_words(n),
                added.join(", ")
            ),
        };
        WordsAdded {
            added,
            skipped,
            summary,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terms_normalize() {
        assert_eq!(term_key("Cafe\u{0301}"), term_key("café"));
    }

    #[test]
    fn two_readings_are_two_cards_and_a_bare_spelling_is_every_card() {
        for (a, b, same) in [
            (("长", Some("cháng")), (" 长", Some("cha\u{0301}ng")), true),
            (("长", Some("cháng")), ("长", Some("zhǎng")), false),
            (("长", None), ("长", Some("zhǎng")), true),
            (("长", Some("zhǎng")), ("长", None), true),
            (("Hola", None), ("hola", None), true),
            (("hola", None), ("adiós", None), false),
        ] {
            assert_eq!(same_card(a, b), same, "{a:?} {b:?}");
            assert_eq!(!Taken::of([a]).claim(b.0, b.1), same, "{a:?} {b:?}");
        }
        assert_eq!(reading_key(" Zì xíng chē "), "zìxíngchē");
    }
}
