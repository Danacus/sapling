//! Character writing: a memory of its own beside the words', never inside it.
//!
//! A character is practised by writing it, blanked, inside a word the learner
//! knows. Each `characterPracticed` is one row in `characterPractices`, and
//! `characters` holds the fold — an FSRS card (`sapling-srs`, unchanged), the
//! ladder level, a count — over a character's practices in `(at, event id)`
//! order. Nothing here writes to `items`, `reviews` or any challenge table:
//! the words are only read, to pick what to practise, and nothing about a word
//! reads this back. The ladder is decided here; the page only draws it.

use std::collections::HashSet;

use serde::Serialize;
use serde_json::Value;
use ts_rs::TS;

use crate::sql::{Param, Result, Row, Sql};
use sapling_domain::events::CharacterPracticed;
use sapling_domain::writing::{is_han, WRITING_LEVELS};
use sapling_srs::{item_srs, new_card_state, review_card, FsrsCardState, Grade, ItemSrs};

/// A word's FSRS stability, in days, from which its characters are offered.
pub const MIN_WORD_STABILITY_DAYS: f64 = 7.0;

/// New characters one session offers, after everything due.
pub const NEW_PER_SESSION: usize = 5;

/// Mistakes at which an answer is a fail whatever else happened.
pub const FAIL_MISTAKES: u32 = 4;

/// Mistakes a clean pass may have.
pub const CLEAN_MISTAKES: u32 = 1;

/// The top of the ladder: recall with no outline and no hints.
const TOP_LEVEL: u8 = WRITING_LEVELS - 1;

/// Below this the outline is shown (demo, trace), so the best grade is Hard.
const RECALL_LEVEL: u8 = 2;

fn failed(p: &CharacterPracticed) -> bool {
    p.hinted || p.mistakes >= FAIL_MISTAKES
}

/// The grade a practice files. A hint or many mistakes is Again; with the
/// outline visible the best is Hard, since tracing is not recall; from memory
/// a clean write is Good and a few slips Hard. Never Easy.
pub fn grade_of(p: &CharacterPracticed) -> Grade {
    if failed(p) {
        Grade::Again
    } else if p.level < RECALL_LEVEL || p.mistakes > 0 {
        Grade::Hard
    } else {
        Grade::Good
    }
}

/// The level after a practice: a clean pass (no hint, at most one mistake)
/// climbs one, a fail drops one, anything else stays.
pub fn next_level(p: &CharacterPracticed) -> u8 {
    if failed(p) {
        p.level.saturating_sub(1)
    } else if p.mistakes <= CLEAN_MISTAKES {
        (p.level + 1).min(TOP_LEVEL)
    } else {
        p.level
    }
}

/// A character's fold, as `getCharacters` reads it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WritingCharacter {
    pub character: String,
    /// The ladder level the next practice is shown at, `0..=3`.
    pub level: u8,
    pub review_count: f64,
    pub last_practised_at: f64,
    #[ts(type = "unknown")]
    pub fsrs_card: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub srs: Option<ItemSrs>,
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
    /// Never practised: offered from a word at least a week stable.
    pub is_new: bool,
    pub prompt: WritingPrompt,
}

/* ---- The fold ------------------------------------------------------------- */

struct Practice {
    at: f64,
    fact: CharacterPracticed,
}

fn practice_from(row: &Row) -> Result<Practice> {
    Ok(Practice {
        at: row.f64("at")?,
        fact: CharacterPracticed {
            character: row.text("character")?.to_owned(),
            level: row.f64("level")? as u8,
            mistakes: row.f64("mistakes")? as u32,
            hinted: row.f64("hinted")? != 0.0,
            item_id: row.text("itemId")?.to_owned(),
            word: row.text("word")?.to_owned(),
        },
    })
}

fn reviewed(card: &FsrsCardState, practice: &Practice) -> Result<FsrsCardState> {
    review_card(card, grade_of(&practice.fact), practice.at).map_err(crate::sql::Error)
}

/// `characterPracticed`'s merge rule. The newest practice by `(at, event id)`
/// folds onto the stored card; an older one arriving late refolds the
/// character from its first practice, so every arrival order agrees.
pub fn on_practice(sql: &dyn Sql, id: &str, at: f64, p: &CharacterPracticed) -> Result<()> {
    if !p.is_valid()
        || !sql
            .query(
                "SELECT 1 FROM characterPractices WHERE id = ?",
                &[Param::text(id)],
            )?
            .is_empty()
    {
        return Ok(());
    }
    sql.exec(
        "INSERT INTO characterPractices (id, character, at, level, mistakes, hinted, itemId, word)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            Param::text(id),
            Param::text(&p.character),
            Param::number(at),
            Param::Integer(i64::from(p.level)),
            Param::Integer(i64::from(p.mistakes)),
            Param::flag(p.hinted),
            Param::text(&p.item_id),
            Param::text(&p.word),
        ],
    )?;
    let held = sql.query(
        "SELECT fsrsCard, reviewCount, lastPractisedAt, lastEventId FROM characters WHERE character = ?",
        &[Param::text(&p.character)],
    )?;
    let practice = Practice {
        at,
        fact: p.clone(),
    };
    match held.first() {
        None => write(
            sql,
            &reviewed(&new_card_state(at), &practice)?,
            1,
            &practice,
            id,
        ),
        Some(row)
            if at
                .total_cmp(&row.f64("lastPractisedAt")?)
                .then_with(|| id.cmp(row.text("lastEventId").unwrap_or("")))
                .is_gt() =>
        {
            let card: FsrsCardState = serde_json::from_str(row.text("fsrsCard")?)?;
            let count = row.f64("reviewCount")? as i64 + 1;
            write(sql, &reviewed(&card, &practice)?, count, &practice, id)
        }
        Some(_) => refold(sql, &p.character),
    }
}

fn refold(sql: &dyn Sql, character: &str) -> Result<()> {
    let rows = sql.query(
        "SELECT id, character, at, level, mistakes, hinted, itemId, word FROM characterPractices
         WHERE character = ? ORDER BY at, id",
        &[Param::text(character)],
    )?;
    let practices: Vec<Practice> = rows.iter().map(practice_from).collect::<Result<_>>()?;
    let (Some(first), Some(last), Some(last_row)) =
        (practices.first(), practices.last(), rows.last())
    else {
        return Ok(());
    };
    let mut card = new_card_state(first.at);
    for practice in &practices {
        card = reviewed(&card, practice)?;
    }
    write(
        sql,
        &card,
        practices.len() as i64,
        last,
        last_row.text("id")?,
    )
}

fn write(
    sql: &dyn Sql,
    card: &FsrsCardState,
    count: i64,
    last: &Practice,
    last_id: &str,
) -> Result<()> {
    sql.exec(
        "INSERT OR REPLACE INTO characters
           (character, fsrsCard, reviewCount, level, lastPractisedAt, lastEventId)
         VALUES (?, ?, ?, ?, ?, ?)",
        &[
            Param::text(&last.fact.character),
            Param::text(serde_json::to_string(card)?),
            Param::Integer(count),
            Param::Integer(i64::from(next_level(&last.fact))),
            Param::number(last.at),
            Param::text(last_id),
        ],
    )
}

/* ---- Reads ---------------------------------------------------------------- */

fn character_from(row: &Row, now: f64) -> Result<WritingCharacter> {
    let fsrs_card: Value = serde_json::from_str(row.text("fsrsCard")?)?;
    let srs = serde_json::from_value::<FsrsCardState>(fsrs_card.clone())
        .ok()
        .map(|card| item_srs(&card, now));
    Ok(WritingCharacter {
        character: row.text("character")?.to_owned(),
        level: row.f64("level")? as u8,
        review_count: row.f64("reviewCount")?,
        last_practised_at: row.f64("lastPractisedAt")?,
        fsrs_card,
        srs,
    })
}

/// Every practised character, by character.
pub fn characters(sql: &dyn Sql, now: f64) -> Result<Vec<WritingCharacter>> {
    sql.query("SELECT * FROM characters ORDER BY character", &[])?
        .iter()
        .map(|row| character_from(row, now))
        .collect()
}

/// One character's fold, or `None` before its first practice.
pub fn character(sql: &dyn Sql, character: &str, now: f64) -> Result<Option<WritingCharacter>> {
    sql.query(
        "SELECT * FROM characters WHERE character = ?",
        &[Param::text(character)],
    )?
    .first()
    .map(|row| character_from(row, now))
    .transpose()
}

fn prompt_from(row: &Row) -> Result<WritingPrompt> {
    Ok(WritingPrompt {
        item_id: row.text("id")?.to_owned(),
        word: row.text("term")?.to_owned(),
        meaning: row.text("meaning")?.to_owned(),
    })
}

/// The distinct Han characters of `term`, in order.
fn han_of(term: &str) -> Vec<char> {
    let mut seen = HashSet::new();
    term.chars()
        .filter(|c| is_han(*c) && seen.insert(*c))
        .collect()
}

/// A session: every character due at `now`, soonest due first, each asked
/// inside its strongest word (one with no word left is passed over), then up
/// to `new_limit` characters never practised, from the words at least
/// [`MIN_WORD_STABILITY_DAYS`] stable, strongest word first.
pub fn session(sql: &dyn Sql, now: f64, new_limit: usize) -> Result<Vec<WritingCard>> {
    let mut cards = Vec::new();
    let due = sql.query(
        "SELECT character, level FROM characters
         WHERE json_extract(fsrsCard, '$.due') <= ?
         ORDER BY json_extract(fsrsCard, '$.due'), character",
        &[Param::number(now)],
    )?;
    for row in &due {
        let character = row.text("character")?;
        let strongest = sql.query(
            "SELECT id, term, meaning FROM items WHERE instr(term, ?) > 0
             ORDER BY json_extract(fsrsCard, '$.stability') DESC, id LIMIT 1",
            &[Param::text(character)],
        )?;
        if let Some(word) = strongest.first() {
            cards.push(WritingCard {
                character: character.to_owned(),
                level: row.f64("level")? as u8,
                is_new: false,
                prompt: prompt_from(word)?,
            });
        }
    }

    let practised: HashSet<String> = sql
        .query("SELECT character FROM characters", &[])?
        .iter()
        .map(|row| row.text("character").map(str::to_owned))
        .collect::<Result<_>>()?;
    let stable = sql.query(
        "SELECT id, term, meaning FROM items
         WHERE json_extract(fsrsCard, '$.stability') >= ?
         ORDER BY json_extract(fsrsCard, '$.stability') DESC, id",
        &[Param::number(MIN_WORD_STABILITY_DAYS)],
    )?;
    let mut offered = HashSet::new();
    'words: for row in &stable {
        for c in han_of(row.text("term")?) {
            if offered.len() >= new_limit {
                break 'words;
            }
            let character = c.to_string();
            if practised.contains(&character) || offered.contains(&c) {
                continue;
            }
            offered.insert(c);
            cards.push(WritingCard {
                character,
                level: 0,
                is_new: true,
                prompt: prompt_from(row)?,
            });
        }
    }
    Ok(cards)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn practice(level: u8, mistakes: u32, hinted: bool) -> CharacterPracticed {
        CharacterPracticed {
            character: "学".into(),
            level,
            mistakes,
            hinted,
            item_id: "i".into(),
            word: "学生".into(),
        }
    }

    #[test]
    fn a_hint_or_many_mistakes_is_again() {
        for level in 0..WRITING_LEVELS {
            assert_eq!(grade_of(&practice(level, 0, true)), Grade::Again);
            assert_eq!(
                grade_of(&practice(level, FAIL_MISTAKES, false)),
                Grade::Again
            );
        }
    }

    #[test]
    fn tracing_is_at_best_hard() {
        for level in [0, 1] {
            assert_eq!(grade_of(&practice(level, 0, false)), Grade::Hard);
            assert_eq!(grade_of(&practice(level, 3, false)), Grade::Hard);
        }
    }

    #[test]
    fn recall_is_good_when_clean_and_hard_with_a_few_slips() {
        for level in [2, 3] {
            assert_eq!(grade_of(&practice(level, 0, false)), Grade::Good);
            assert_eq!(grade_of(&practice(level, 1, false)), Grade::Hard);
            assert_eq!(grade_of(&practice(level, 3, false)), Grade::Hard);
        }
    }

    #[test]
    fn a_clean_pass_climbs_and_a_fail_drops() {
        assert_eq!(next_level(&practice(0, 0, false)), 1);
        assert_eq!(next_level(&practice(1, 1, false)), 2);
        assert_eq!(next_level(&practice(2, 0, false)), 3);
        assert_eq!(next_level(&practice(3, 0, false)), 3, "the top holds");
        assert_eq!(
            next_level(&practice(2, 2, false)),
            2,
            "neither clean nor failed"
        );
        assert_eq!(next_level(&practice(2, 3, false)), 2);
        assert_eq!(next_level(&practice(2, 0, true)), 1, "a hint is a fail");
        assert_eq!(next_level(&practice(3, FAIL_MISTAKES, false)), 2);
        assert_eq!(next_level(&practice(0, 1, true)), 0, "the bottom holds");
    }

    #[test]
    fn a_term_gives_its_distinct_han_characters() {
        assert_eq!(han_of("谢谢你"), vec!['谢', '你']);
        assert_eq!(han_of("T恤"), vec!['恤']);
        assert_eq!(han_of("hola"), Vec::<char>::new());
    }
}
