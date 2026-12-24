//! The Writing deck (`docs/cards.md`): `build` cards, and `write` cards for a
//! learner who asked for them, each character blanked inside the strongest word
//! that holds it.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::cards::{self, order_owed, owed, CardRow, QueueKind, ReviewFiled, MAX_DURATION_MS};
use crate::core::Core;
use crate::sql::{Error, Result, Sql};
use sapling_challenges::rng::Rng;
use sapling_domain::cards::write::Written;
use sapling_domain::cards::{
    CardId, CardStatus, Deck, Entry, ReviewOrder, ReviewSettings, Template,
};
use sapling_domain::day::LocalDay;
use sapling_domain::events::CardReviewed;
use sapling_domain::writing::{is_han, WRITING_LEVELS};
use sapling_hanzi::Build;

/// New characters one session offers by default, after everything due.
const NEW_PER_SESSION: usize = 5;

/// The tiles a level offers, right ones included.
const TILES: [usize; WRITING_LEVELS as usize] = [4, 6, 8, 8];

/// From this level the tiles name no meaning.
const BARE_TILES_LEVEL: u8 = 2;

/// From this level the shape of the character is not shown.
const NO_LAYOUT_LEVEL: u8 = 3;

/// Words shown beside a finished character that share a part with it.
const KIN: usize = 3;

/// One character built or written, as `/write` files it.
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WritingPractice {
    /// `build` or `write`.
    pub template: Template,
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

/// What a part does in its character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PartRole {
    Meaning,
    Sound,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CharacterPart {
    pub part: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub reading: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub meaning: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub role: Option<PartRole>,
    /// Already in place when the card opens.
    pub given: bool,
}

/// A part to pick, right or wrong.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PartTile {
    pub part: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub meaning: Option<String>,
}

/// Another word the learner knows, one of whose characters shares a part.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KinWord {
    pub word: String,
    pub meaning: String,
    pub character: String,
    pub part: String,
}

/// A character to put together, and what to tell once it stands.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CharacterBuild {
    /// The Ideographic Description Sequence, its parts in the order of `parts`.
    pub layout: String,
    pub show_layout: bool,
    pub parts: Vec<CharacterPart>,
    /// Per stroke, in writing order, the index of its part.
    pub strokes: Vec<u8>,
    pub tiles: Vec<PartTile>,
    /// Why it is built so, where no part gives the sound.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hint: Option<String>,
    pub kin: Vec<KinWord>,
}

/// One character of this session.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WritingCard {
    pub character: String,
    pub level: u8,
    /// Its card was never reviewed.
    pub is_new: bool,
    pub prompt: WritingPrompt,
    /// Held by a `build` card; one without is written stroke by stroke.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub build: Option<CharacterBuild>,
}

const CHARACTER_TEMPLATES: &str = "('build', 'write')";

/// A word that can hold a character, with its `read` stability.
struct Holder {
    prompt: WritingPrompt,
    stability: f64,
}

/// A card the session asks, and the word it is asked inside.
struct Pick<'a> {
    template: Template,
    character: char,
    level: u8,
    /// 0 for a new card.
    reviews: u64,
    holder: &'a Holder,
}

impl Pick<'_> {
    fn card(&self, holders: &[Holder]) -> WritingCard {
        // Another order each time, the same one until it is answered.
        let seed = (u64::from(u32::from(self.character)) << 32) | self.reviews;
        WritingCard {
            character: self.character.to_string(),
            level: self.level,
            is_new: self.reviews == 0,
            prompt: self.holder.prompt.clone(),
            build: sapling_hanzi::build(self.character)
                .filter(|_| self.template == Template::Build)
                .map(|build| character_build(build, self.level, seed, holders)),
        }
    }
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
        let card = CardId::new(practice.template, &practice.character);
        let written = Written {
            level: practice.level,
            mistakes: practice.mistakes,
            hinted: practice.hinted,
        };
        let Some((grade, _)) = practice.template.graded(written) else {
            return Err(Error("That card is graded in Review.".into()));
        };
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
        let holders = holders(self.sql())?;
        let (picks, _) = pick(self.sql(), self.day(), self.now(), limit, &holders)?;
        Ok(picks.iter().map(|p| p.card(&holders)).collect())
    }

    /// How many cards the deck owes now, and how many new ones it would add.
    pub(crate) fn writing_counts(&self) -> Result<(usize, usize)> {
        let holders = holders(self.sql())?;
        let (picks, owed) = pick(self.sql(), self.day(), self.now(), None, &holders)?;
        Ok((owed, picks.len() - owed))
    }
}

/// `build` of `character` as `level` asks it. `seed` settles the tiles' order.
fn character_build(build: &Build, level: u8, seed: u64, holders: &[Holder]) -> CharacterBuild {
    let own = build.parts();
    let role = |part: char| match part {
        _ if build.semantic == Some(part) => Some(PartRole::Meaning),
        _ if build.phonetic == Some(part) => Some(PartRole::Sound),
        _ => None,
    };
    let sounded = build.phonetic.is_some();
    // The part that gives the meaning is the one worth asking first, then any
    // that has one.
    let asked = own
        .iter()
        .position(|p| role(*p) == Some(PartRole::Meaning))
        .or_else(|| {
            own.iter()
                .position(|p| sapling_hanzi::part(*p).meaning.is_some())
        })
        .unwrap_or(0);
    let parts = own.iter().enumerate().map(|(i, part)| {
        let known = sapling_hanzi::part(*part);
        let role = role(*part);
        let meaning = match role {
            Some(PartRole::Meaning) => build.hint.or(known.meaning),
            _ => known.meaning,
        };
        CharacterPart {
            part: part.to_string(),
            reading: known.reading.map(str::to_owned),
            meaning: meaning.map(str::to_owned),
            role,
            given: level == 0 && i != asked,
        }
    });

    let mut picks: Vec<char> = Vec::new();
    for (i, part) in own.iter().enumerate() {
        if (level > 0 || i == asked) && !picks.contains(part) {
            picks.push(*part);
        }
    }
    let count = TILES[usize::from(level.min(WRITING_LEVELS - 1))];
    let wrong = count.saturating_sub(picks.len());
    picks.extend(sapling_hanzi::lookalikes(build, wrong));
    Rng::seeded(seed).shuffle(&mut picks);

    CharacterBuild {
        layout: build.layout.to_owned(),
        show_layout: level < NO_LAYOUT_LEVEL,
        parts: parts.collect(),
        strokes: build.strokes(),
        tiles: picks
            .into_iter()
            .map(|part| PartTile {
                part: part.to_string(),
                meaning: sapling_hanzi::part(part)
                    .meaning
                    .filter(|_| level < BARE_TILES_LEVEL)
                    .map(str::to_owned),
            })
            .collect(),
        hint: build.hint.filter(|_| !sounded).map(str::to_owned),
        kin: kin(build, holders),
    }
}

/// Known words sharing a part, the sound part before the others, strongest
/// first. A character is shown once.
fn kin(build: &Build, holders: &[Holder]) -> Vec<KinWord> {
    let mut parts = build.parts();
    parts.sort_by_key(|p| (build.phonetic != Some(*p), build.semantic != Some(*p)));
    let mut seen = HashSet::from([build.character]);
    let mut out = Vec::new();
    for part in parts {
        for holder in holders.iter().filter(|h| h.stability > 0.0) {
            for c in han_of(&holder.prompt.word) {
                let shares =
                    c == part || sapling_hanzi::build(c).is_some_and(|b| b.parts().contains(&part));
                if out.len() < KIN && shares && seen.insert(c) {
                    out.push(KinWord {
                        word: holder.prompt.word.clone(),
                        meaning: holder.prompt.meaning.clone(),
                        character: c.to_string(),
                        part: part.to_string(),
                    });
                }
            }
        }
    }
    out
}

/// Whether the deck can ask this card at all.
fn askable(template: Template, character: char) -> bool {
    match template {
        Template::Build => sapling_hanzi::build(character).is_some(),
        _ => true,
    }
}

fn threshold(settings: &ReviewSettings, template: Template) -> Option<f64> {
    match settings.entry(template)? {
        Entry::AnyWordReadStability(days) | Entry::ReadStability(days) => Some(days),
        Entry::Added => Some(0.0),
    }
}

/// The Writing deck now and how many of its cards are owed: those first, then
/// new characters up to the day's limit and `new_limit`. A card with no word
/// left to ask it inside is passed over, and so are `write` cards unless the
/// settings ask for strokes. A character comes once: reviewed today on one
/// card, its other waits until tomorrow.
fn pick<'a>(
    sql: &dyn Sql,
    day: &dyn LocalDay,
    now: f64,
    new_limit: Option<usize>,
    holders: &'a [Holder],
) -> Result<(Vec<Pick<'a>>, usize)> {
    let settings = cards::settings(sql)?;
    let served: &[Template] = match settings.strokes() {
        true => &[Template::Build, Template::Write],
        false => &[Template::Build],
    };
    let rows: HashMap<String, CardRow> = cards::card_rows(sql, CHARACTER_TEMPLATES, None)?;
    let statuses = cards::statuses(sql, CHARACTER_TEMPLATES, None)?;
    let suspended = |id: &str| statuses.get(id) == Some(&CardStatus::Suspended);
    let mut word_of: HashMap<char, &Holder> = HashMap::new();
    for h in holders {
        for c in han_of(&h.prompt.word) {
            word_of.entry(c).or_insert(h);
        }
    }
    let first_char = |s: &str| s.chars().next();
    let today = day.local_day(now);
    let sibling_today = |template: Template, c: char| {
        served.iter().any(|t| {
            *t != template
                && rows
                    .get(&CardId::new(*t, &c.to_string()).id())
                    .is_some_and(|row| day.local_day(row.last_at) == today)
        })
    };

    let mut due: Vec<(QueueKind, &CardRow)> = rows
        .values()
        .filter(|row| served.contains(&row.id.template) && !suspended(&row.id.id()))
        .filter_map(|row| owed(row, now).map(|kind| (kind, row)))
        .collect();
    order_owed(&mut due, now, ReviewOrder::Weakest);
    let mut asked: HashSet<char> = HashSet::new();
    let mut out = Vec::new();
    for (_, row) in &due {
        let Some(c) = first_char(&row.id.subject) else {
            continue;
        };
        let Some(holder) = word_of.get(&c) else {
            continue;
        };
        let template = row.id.template;
        if askable(template, c) && !sibling_today(template, c) && asked.insert(c) {
            out.push(Pick {
                template,
                character: c,
                level: row.level.unwrap_or(0),
                reviews: row.reviews as u64,
                holder,
            });
        }
    }
    let owed_count = out.len();

    let left = (settings.new_per_day(Deck::Writing) as usize)
        .saturating_sub(cards::new_today(sql, Deck::Writing, now, day)? as usize)
        .min(new_limit.unwrap_or(usize::MAX));
    // Set active first, then the rule's, strongest word first.
    let mut active: Vec<(Template, char)> = statuses
        .iter()
        .filter(|(_, s)| **s == CardStatus::Active)
        .filter_map(|(id, _)| {
            let id = CardId::parse(id)?;
            Some((id.template, first_char(&id.subject)?))
        })
        .collect();
    active.sort();
    let ruled = holders
        .iter()
        .filter(|h| h.stability > 0.0)
        .flat_map(|h| han_of(&h.prompt.word).into_iter().map(move |c| (h, c)))
        .flat_map(|(h, c)| {
            let enters =
                |t: &&Template| threshold(&settings, **t).is_some_and(|days| h.stability >= days);
            served.iter().filter(enters).map(move |t| (*t, c))
        });
    for (template, c) in active.into_iter().chain(ruled) {
        if out.len() - owed_count >= left {
            break;
        }
        let id = CardId::new(template, &c.to_string()).id();
        let fresh = !rows.contains_key(&id) && !suspended(&id);
        if !served.contains(&template)
            || !fresh
            || !askable(template, c)
            || sibling_today(template, c)
            || asked.contains(&c)
        {
            continue;
        }
        let Some(holder) = word_of.get(&c) else {
            continue;
        };
        asked.insert(c);
        out.push(Pick {
            template,
            character: c,
            level: 0,
            reviews: 0,
            holder,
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
