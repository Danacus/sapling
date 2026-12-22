//! What a use case asks about the learner's words, and the one way a word is added.

use std::collections::HashSet;

use sapling_challenges::brief::{FocusWord, Learner, ReadingStyle, TextBrief};
use sapling_challenges::vocabulary::{term_key, NewWord, Taken, WordKind, WordsAdded};
use sapling_domain::cards::CardMemory;
use sapling_domain::events::{ItemAdded, Payload};
use sapling_domain::types::{ItemKind, KnowledgeItem, LearnerProfile};

use crate::core::Core;
use crate::sql::{Error, Result};

/// Words an ordinary text must use.
const FOCUS_WORDS: usize = 12;
/// Words a micro-story must use: enough to notice, never a bingo card.
const STORY_FOCUS_WORDS: usize = 4;
/// Below this many known words a micro-story may use unlearnt ones too.
const MIN_KNOWN_VOCAB: usize = 20;

/// Trimmed text, or nothing.
pub(crate) fn filled(text: Option<&str>) -> Option<String> {
    text.map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

fn read_card(item: &KnowledgeItem) -> Option<&CardMemory> {
    item.cards.as_ref()?.read.as_ref().filter(|c| c.reviewed())
}

impl Core {
    /// Adds the words the library does not have, by card rather than spelling.
    pub fn add_words(&self, words: &[NewWord]) -> Result<WordsAdded> {
        if words.is_empty() {
            return Err(Error("There are no words to add.".into()));
        }
        let rows = self.query("SELECT term, romanization FROM items", &[])?;
        let held = rows
            .iter()
            .map(|row| Ok((row.text("term")?, filled(row.opt_text("romanization")?))))
            .collect::<Result<Vec<_>>>()?;
        let mut taken = Taken::of(
            held.iter()
                .map(|(term, reading)| (*term, reading.as_deref())),
        );
        let (mut added, mut skipped, mut facts) = (Vec::new(), Vec::new(), Vec::new());
        for word in words {
            let (Some(term), Some(meaning)) =
                (filled(Some(&word.term)), filled(Some(&word.meaning)))
            else {
                return Err(Error("Every word needs a term and a meaning.".into()));
            };
            let romanization = filled(word.romanization.as_deref());
            if !taken.claim(&term, romanization.as_deref()) {
                skipped.push(term);
                continue;
            }
            added.push(term.clone());
            facts.push(Payload::ItemAdded(ItemAdded {
                id: self.new_id(),
                kind: match word.kind {
                    Some(WordKind::Grammar) => ItemKind::Grammar,
                    _ => ItemKind::Vocab,
                },
                term,
                meaning,
                romanization,
                notes: filled(word.notes.as_deref()),
                introduced_at: self.now(),
            }));
        }
        self.commit_all(facts)?;
        Ok(WordsAdded::new(added, skipped))
    }

    /// Who a model call is written for; `None` before onboarding.
    pub fn learner(&self) -> Result<Option<Learner>> {
        let Some(profile) = self.get_profile()? else {
            return Ok(None);
        };
        let rows = self.query("SELECT count(*) AS words FROM items", &[])?;
        let word_count = rows.first().map_or(Ok(0.0), |row| row.f64("words"))? as usize;
        Ok(Some(Learner {
            profile: LearnerProfile::from(&profile),
            word_count,
        }))
    }

    /// What a text in `style` is written from; `None` before onboarding.
    pub fn text_brief(&self, style: ReadingStyle) -> Result<Option<TextBrief>> {
        let Some(learner) = self.learner()? else {
            return Ok(None);
        };
        let items = self.get_all_items()?;
        let mut familiar: Vec<&KnowledgeItem> =
            items.iter().filter(|i| read_card(i).is_some()).collect();
        let strength = |item: &KnowledgeItem| read_card(item).map_or(0.0, |c| c.strength);
        familiar.sort_by(|a, b| strength(b).total_cmp(&strength(a)));

        let mut seen = HashSet::new();
        let mut vocabulary: Vec<String> = Vec::new();
        let marked = self.get_known_terms()?;
        for term in familiar.iter().map(|i| &i.term).chain(&marked) {
            if !term.trim().is_empty() && seen.insert(term_key(term)) {
                vocabulary.push(term.trim().to_owned());
            }
        }
        let known_count = vocabulary.len();
        if style == ReadingStyle::Standard || known_count < MIN_KNOWN_VOCAB {
            for term in items.iter().map(|i| &i.term) {
                if !term.trim().is_empty() && seen.insert(term_key(term)) {
                    vocabulary.push(term.trim().to_owned());
                }
            }
        }

        let focus = match style {
            ReadingStyle::Standard => most_due(&items, self.now(), FOCUS_WORDS),
            ReadingStyle::MicroStory => {
                familiar.sort_by_key(|item| weakness(item));
                let mut focus: Vec<&KnowledgeItem> = familiar;
                for item in most_due(&items, self.now(), items.len()) {
                    if !focus.iter().any(|held| held.id == item.id) {
                        focus.push(item);
                    }
                }
                focus.truncate(STORY_FOCUS_WORDS);
                focus
            }
        };
        Ok(Some(TextBrief {
            learner,
            vocabulary,
            focus: focus
                .into_iter()
                .map(|item| FocusWord {
                    term: item.term.clone(),
                    meaning: item.meaning.clone(),
                })
                .collect(),
            known_count,
        }))
    }
}

/// Most overdue first; a word never reviewed counts as due now.
fn most_due(items: &[KnowledgeItem], now: f64, count: usize) -> Vec<&KnowledgeItem> {
    let due = |item: &KnowledgeItem| read_card(item).and_then(|c| c.due).unwrap_or(now);
    let mut sorted: Vec<&KnowledgeItem> = items.iter().collect();
    sorted.sort_by(|a, b| due(a).total_cmp(&due(b)));
    sorted.truncate(count);
    sorted
}

/// Orders the words that gain most from being read again first: leeches, then
/// lapses, then the least remembered.
fn weakness(item: &KnowledgeItem) -> (bool, i64, i64, i64) {
    let Some(card) = read_card(item) else {
        return (true, 0, 0, 0);
    };
    let millionths = |n: f64| (n * 1e6) as i64;
    (
        !card.leech,
        -(card.lapses as i64),
        millionths(card.retrievability),
        millionths(card.strength),
    )
}
