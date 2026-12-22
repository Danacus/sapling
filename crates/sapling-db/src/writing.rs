//! The Writing deck: `write` cards (`docs/cards.md`), each character written
//! blanked inside the strongest word that holds it.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::cards::{self, order_owed, owed, CardRow, QueueKind, ReviewFiled, MAX_DURATION_MS};
use crate::core::Core;
use crate::sql::{Error, Result, Sql};
use sapling_domain::cards::write::{grade_of, Written};
use sapling_domain::cards::{CardId, CardStatus, Deck, Entry, ReviewOrder, Template};
use sapling_domain::day::LocalDay;
use sapling_domain::events::CardReviewed;
use sapling_domain::writing::is_han;

/// New characters one session offers by default, after everything due.
const NEW_PER_SESSION: usize = 5;

/// One character written, as `/write` files it.
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WritingPractice {
    pub character: String,
    pub level: u8,
    pub mistakes: u32,
    pub hinted: bool,
    pub item_id: String,
    pub word: String,
    pub duration_ms: f64,
}

/// The word a character is asked inside: its strongest one.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WritingPrompt {
    pub item_id: String,
    pub word: String,
    pub meaning: String,
}

/// One character to write this session.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WritingCard {
    pub character: String,
    pub level: u8,
    /// Never written before.
    pub is_new: bool,
    pub prompt: WritingPrompt,
}

const WRITE: &str = "('write')";

/// A word that can hold a character, with its `read` stability.
struct Holder {
    prompt: WritingPrompt,
    stability: f64,
}

/// Strongest first, so the first holder of a character is its word.
fn holders(sql: &dyn Sql) -> Result<Vec<Holder>> {
    let mut out: Vec<Holder> = sql
        .query(
            "SELECT i.id AS id, i.term AS term, i.meaning AS meaning,
                    coalesce(json_extract(c.fsrsCard, '$.stability'), 0) AS stability
             FROM items i LEFT JOIN cards c ON c.id = 'read:' || i.id
             WHERE trim(i.term) <> '' AND trim(i.meaning) <> ''",
            &[],
        )?
        .iter()
        .map(|row| {
            Ok(Holder {
                prompt: WritingPrompt {
                    item_id: row.text("id")?.to_owned(),
                    word: row.text("term")?.to_owned(),
                    meaning: row.text("meaning")?.to_owned(),
                },
                stability: row.f64("stability")?,
            })
        })
        .collect::<Result<_>>()?;
    out.sort_by(|a, b| {
        b.stability
            .total_cmp(&a.stability)
            .then_with(|| a.prompt.item_id.cmp(&b.prompt.item_id))
    });
    Ok(out)
}

/// The distinct Han characters of `term`, in order.
fn han_of(term: &str) -> Vec<char> {
    let mut seen = HashSet::new();
    term.chars()
        .filter(|c| is_han(*c) && seen.insert(*c))
        .collect()
}

impl Core {
    /// The grade is computed from the facts, never pressed.
    pub fn record_writing(&self, practice: &WritingPractice) -> Result<ReviewFiled> {
        let card = CardId::new(Template::Write, &practice.character);
        let grade = grade_of(Written {
            level: practice.level,
            mistakes: practice.mistakes,
            hinted: practice.hinted,
        });
        let duration_ms = practice.duration_ms.clamp(0.0, MAX_DURATION_MS);
        let review = CardReviewed {
            level: Some(practice.level),
            mistakes: Some(practice.mistakes),
            hinted: Some(practice.hinted),
            item_id: Some(practice.item_id.clone()),
            word: Some(practice.word.clone()),
            ..CardReviewed::of(&card, f64::from(grade as u8), duration_ms)
        };
        if !review.is_valid() {
            return Err(Error(
                "A practice names one Han character at a level from 0 to 3.".into(),
            ));
        }
        self.file_review(review)
    }

    pub fn writing_session(&self, new_limit: Option<usize>) -> Result<Vec<WritingCard>> {
        let limit = Some(new_limit.unwrap_or(NEW_PER_SESSION));
        Ok(session(self.sql(), self.day(), self.now(), limit)?.0)
    }
}

/// The Writing deck now and how many of its cards are owed: those first, then
/// new characters up to the day's limit and `new_limit`. A card with no word
/// left to ask it inside is passed over.
pub fn session(
    sql: &dyn Sql,
    day: &dyn LocalDay,
    now: f64,
    new_limit: Option<usize>,
) -> Result<(Vec<WritingCard>, usize)> {
    let settings = cards::settings(sql)?;
    let rows: HashMap<String, CardRow> = cards::card_rows(sql, WRITE, None)?;
    let statuses = cards::statuses(sql, WRITE, None)?;
    let suspended = |id: &str| statuses.get(id) == Some(&CardStatus::Suspended);
    let holders = holders(sql)?;
    let mut word_of: HashMap<char, &Holder> = HashMap::new();
    for h in &holders {
        for c in han_of(&h.prompt.word) {
            word_of.entry(c).or_insert(h);
        }
    }
    let first_char = |s: &str| s.chars().next();

    let mut due: Vec<(QueueKind, &CardRow)> = rows
        .values()
        .filter(|row| !suspended(&row.id.id()))
        .filter_map(|row| owed(row, now).map(|kind| (kind, row)))
        .collect();
    order_owed(&mut due, now, ReviewOrder::Weakest);
    let mut out = Vec::new();
    let mut owed_count = 0;
    for (_, row) in &due {
        let Some(holder) = first_char(&row.id.subject).and_then(|c| word_of.get(&c)) else {
            continue;
        };
        owed_count += 1;
        out.push(WritingCard {
            character: row.id.subject.clone(),
            level: row.level.unwrap_or(0),
            is_new: false,
            prompt: holder.prompt.clone(),
        });
    }

    let left = (settings.new_per_day(Deck::Writing) as usize)
        .saturating_sub(cards::new_today(sql, Deck::Writing, now, day)? as usize)
        .min(new_limit.unwrap_or(usize::MAX));
    let threshold = match settings.entry(Template::Write) {
        Some(Entry::AnyWordReadStability(days)) | Some(Entry::ReadStability(days)) => Some(days),
        Some(Entry::Added) => Some(0.0),
        None => None,
    };
    let fresh = |c: char| {
        let id = CardId::new(Template::Write, &c.to_string()).id();
        !rows.contains_key(&id) && !suspended(&id)
    };
    let mut offered: HashSet<char> = HashSet::new();
    // Set active first, then the rule's, strongest word first.
    let mut active: Vec<char> = statuses
        .iter()
        .filter(|(_, s)| **s == CardStatus::Active)
        .filter_map(|(id, _)| CardId::parse(id).and_then(|c| first_char(&c.subject)))
        .collect();
    active.sort();
    let ruled = holders
        .iter()
        .filter(|h| threshold.is_some_and(|days| h.stability > 0.0 && h.stability >= days))
        .flat_map(|h| han_of(&h.prompt.word));
    for c in active.into_iter().chain(ruled) {
        if offered.len() >= left {
            break;
        }
        if !fresh(c) || offered.contains(&c) {
            continue;
        }
        let Some(holder) = word_of.get(&c) else {
            continue;
        };
        offered.insert(c);
        out.push(WritingCard {
            character: c.to_string(),
            level: 0,
            is_new: true,
            prompt: holder.prompt.clone(),
        });
    }
    Ok((out, owed_count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_term_gives_its_distinct_han_characters() {
        assert_eq!(han_of("谢谢你"), vec!['谢', '你']);
        assert_eq!(han_of("T恤"), vec!['恤']);
        assert_eq!(han_of("hola"), Vec::<char>::new());
    }
}
