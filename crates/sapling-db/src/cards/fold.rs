//! A card's state is the fold of its reviews in `(at, id)` order under its
//! template's retention, whatever order they arrived in: the newest folds onto
//! the stored card, anything else refolds it.

use serde_json::{json, Value};

use super::{settings, tombstoned, MAX_DURATION_MS, WORD_TEMPLATES};
use crate::learned;
use crate::schema::review_key;
use crate::sql::{Error, Param, Result, Row, Sql};
use sapling_domain::cards::write::{grade_of, next_level, Written};
use sapling_domain::cards::{CardId, Template};
use sapling_domain::events::{
    CardReviewUndone, CardReviewed, CharacterPracticed, ItemReviewed, ReviewAmended,
};
use sapling_srs::{new_card_state, review_card_at, FsrsCardState, Grade};

struct Review {
    id: String,
    at: f64,
    grade: f64,
    duration_ms: f64,
    legacy: bool,
    /// A `write` review's, as stored.
    facts: Option<Value>,
}

impl Review {
    /// Legacy reviews are keyed by [`review_key`], so a duplicate collapses.
    fn legacy(item_id: &str, at: f64, device: &str, grade: f64) -> Review {
        Review {
            id: review_key(item_id, at, device),
            at,
            grade,
            duration_ms: 0.0,
            legacy: true,
            facts: None,
        }
    }

    fn written(&self) -> Option<Written> {
        let facts = self.facts.as_ref()?;
        Some(Written {
            level: u8::try_from(facts.get("level")?.as_u64()?).ok()?,
            mistakes: u32::try_from(facts.get("mistakes")?.as_u64()?).ok()?,
            hinted: facts.get("hinted")?.as_bool()?,
        })
    }
}

fn facts_of(w: Written, item_id: &str, word: &str) -> Value {
    json!({ "level": w.level, "mistakes": w.mistakes, "hinted": w.hinted, "itemId": item_id, "word": word })
}

pub fn on_reviewed(sql: &dyn Sql, id: &str, at: f64, p: &CardReviewed) -> Result<()> {
    let Some(card) = p.card_id() else {
        return Ok(());
    };
    let facts = match (&p.item_id, &p.word, p.written()) {
        (Some(item_id), Some(word), Some(written)) => Some(facts_of(written, item_id, word)),
        _ => None,
    };
    let review = Review {
        id: id.to_owned(),
        at,
        grade: p.grade,
        duration_ms: p.duration_ms,
        legacy: p.legacy.unwrap_or(false),
        facts,
    };
    insert(sql, &card, &review)
}

pub fn on_legacy_reviewed(sql: &dyn Sql, p: &ItemReviewed) -> Result<()> {
    let review = Review::legacy(&p.item_id, p.at, &p.device, p.grade);
    insert(sql, &CardId::new(Template::Read, &p.item_id), &review)
}

pub fn on_legacy_amended(sql: &dyn Sql, p: &ReviewAmended) -> Result<()> {
    let card = CardId::new(Template::Read, &p.item_id);
    if tombstoned(sql, &card)? {
        return Ok(());
    }
    learned::on_review(sql, p.replaces.map_or(p.at, |r| r.min(p.at)))?;
    if let Some(replaces) = p.replaces {
        delete_review(sql, &review_key(&p.item_id, replaces, &p.device))?;
    }
    let review = Review::legacy(&p.item_id, p.at, &p.device, p.grade);
    write_review(sql, "INSERT OR REPLACE", &card, &review)?;
    refold(sql, &card)
}

pub fn on_character_practiced(
    sql: &dyn Sql,
    id: &str,
    at: f64,
    p: &CharacterPracticed,
) -> Result<()> {
    if !p.is_valid() {
        return Ok(());
    }
    let written = Written {
        level: p.level,
        mistakes: p.mistakes,
        hinted: p.hinted,
    };
    let review = Review {
        id: id.to_owned(),
        at,
        grade: f64::from(grade_of(written) as u8),
        duration_ms: 0.0,
        legacy: false,
        facts: Some(facts_of(written, &p.item_id, &p.word)),
    };
    insert(sql, &CardId::new(Template::Write, &p.character), &review)
}

/// The review leaves its card's fold, and stays out if it arrives later.
pub fn on_undone(sql: &dyn Sql, p: &CardReviewUndone) -> Result<()> {
    let id = [Param::text(&p.review_id)];
    sql.exec("INSERT OR IGNORE INTO cardUndos (reviewId) VALUES (?)", &id)?;
    sql.exec("DELETE FROM reviewTime WHERE id = ?", &id)?;
    let Some(row) = sql.row("SELECT card, at FROM cardReviews WHERE id = ?", &id)? else {
        return Ok(());
    };
    let Some(card) = CardId::parse(row.text("card")?) else {
        return Ok(());
    };
    if card.template != Template::Write {
        learned::on_review(sql, row.f64("at")?)?;
    }
    delete_review(sql, &p.review_id)?;
    refold(sql, &card)
}

/// A deleted word takes its word cards, their reviews and statuses.
pub fn on_word_deleted(sql: &dyn Sql, item_id: &str) -> Result<()> {
    for table in ["cardReviews", "cards", "cardStatuses"] {
        sql.exec(
            &format!("DELETE FROM {table} WHERE subject = ? AND template IN {WORD_TEMPLATES}"),
            &[Param::text(item_id)],
        )?;
    }
    Ok(())
}

fn delete_review(sql: &dyn Sql, id: &str) -> Result<()> {
    sql.exec("DELETE FROM cardReviews WHERE id = ?", &[Param::text(id)])
}

fn write_review(sql: &dyn Sql, verb: &str, card: &CardId, r: &Review) -> Result<()> {
    sql.exec(
        &format!(
            "{verb} INTO cardReviews (id, card, template, subject, at, grade, durationMs, legacy, facts)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)"
        ),
        &[
            Param::text(&r.id),
            Param::text(card.id()),
            Param::text(card.template.as_str()),
            Param::text(&card.subject),
            Param::number(r.at),
            Param::number(r.grade),
            Param::number(r.duration_ms.clamp(0.0, MAX_DURATION_MS)),
            Param::flag(r.legacy),
            Param::opt_json(r.facts.as_ref())?,
        ],
    )
}

fn insert(sql: &dyn Sql, card: &CardId, r: &Review) -> Result<()> {
    let id = [Param::text(&r.id)];
    if sql.exists("SELECT 1 FROM cardUndos WHERE reviewId = ?", &id)?
        || sql.exists("SELECT 1 FROM cardReviews WHERE id = ?", &id)?
    {
        return Ok(());
    }
    // Study time outlives the word: a total a leaderboard was handed must not
    // shrink. A legacy review was a practice answer, already in `results`.
    if card.template != Template::Write && !r.legacy {
        sql.exec(
            "INSERT OR IGNORE INTO reviewTime (id, at, durationMs) VALUES (?, ?, ?)",
            &[
                Param::text(&r.id),
                Param::number(r.at),
                Param::number(r.duration_ms.clamp(0.0, MAX_DURATION_MS)),
            ],
        )?;
    }
    if tombstoned(sql, card)? {
        return Ok(());
    }
    write_review(sql, "INSERT OR IGNORE", card, r)?;
    if card.template != Template::Write {
        learned::on_review(sql, r.at)?;
    }
    let held = sql.row(
        "SELECT fsrsCard, reviews, firstReviewAt, lastReviewAt, lastReviewId FROM cards WHERE id = ?",
        &[Param::text(card.id())],
    )?;
    let retention = settings(sql)?.retention(card.template);
    let Some(row) = held else {
        let state = fold_one(&new_card_state(r.at), r, retention)?;
        return write_card(sql, card, &state, 1, r.at, r);
    };
    let newest =
        r.at.total_cmp(&row.f64("lastReviewAt")?)
            .then_with(|| r.id.as_str().cmp(row.text("lastReviewId").unwrap_or("")))
            .is_gt();
    if !newest {
        return refold(sql, card);
    }
    let state = fold_one(&row.json("fsrsCard")?, r, retention)?;
    let reviews = row.f64("reviews")? as i64 + 1;
    write_card(sql, card, &state, reviews, row.f64("firstReviewAt")?, r)
}

fn fold_one(state: &FsrsCardState, r: &Review, retention: f64) -> Result<FsrsCardState> {
    let grade = Grade::from_f64(r.grade).map_err(Error)?;
    review_card_at(state, grade, r.at, retention).map_err(Error)
}

fn write_card(
    sql: &dyn Sql,
    card: &CardId,
    state: &FsrsCardState,
    reviews: i64,
    first_at: f64,
    last: &Review,
) -> Result<()> {
    // Only a `write` card has a ladder level.
    let level = match card.template {
        Template::Write => last.written().map(next_level),
        _ => None,
    };
    sql.exec(
        "INSERT OR REPLACE INTO cards
           (id, template, subject, fsrsCard, reviews, firstReviewAt, lastReviewAt, lastReviewId, level)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            Param::text(card.id()),
            Param::text(card.template.as_str()),
            Param::text(&card.subject),
            Param::json(state)?,
            Param::Integer(reviews),
            Param::number(first_at),
            Param::number(last.at),
            Param::text(&last.id),
            Param::opt_number(level.map(f64::from)),
        ],
    )
}

fn review_from(row: &Row) -> Result<Review> {
    Ok(Review {
        id: row.text("id")?.to_owned(),
        at: row.f64("at")?,
        grade: row.f64("grade")?,
        duration_ms: row.f64("durationMs")?,
        legacy: row.f64("legacy")? != 0.0,
        facts: row.opt_json("facts")?,
    })
}

/// Replays one card's reviews from a fresh card; none left removes it.
pub(super) fn refold(sql: &dyn Sql, card: &CardId) -> Result<()> {
    let reviews: Vec<Review> = sql
        .query(
            "SELECT id, at, grade, durationMs, legacy, facts FROM cardReviews
             WHERE card = ? ORDER BY at, id",
            &[Param::text(card.id())],
        )?
        .iter()
        .map(review_from)
        .collect::<Result<_>>()?;
    let (Some(first), Some(last)) = (reviews.first(), reviews.last()) else {
        return sql.exec("DELETE FROM cards WHERE id = ?", &[Param::text(card.id())]);
    };
    let retention = settings(sql)?.retention(card.template);
    let mut state = new_card_state(first.at);
    for r in &reviews {
        state = fold_one(&state, r, retention)?;
    }
    write_card(sql, card, &state, reviews.len() as i64, first.at, last)
}

/// One card's whole history.
pub struct CardFold {
    pub card: CardId,
    pub steps: Vec<Step>,
}

/// One review, and the state it left the card in.
pub struct Step {
    pub at: f64,
    pub legacy: bool,
    pub state: FsrsCardState,
}

impl Step {
    pub fn stability(&self) -> f64 {
        f64::from(self.state.stability)
    }
}

/// Every card's history that a read may show: word cards while their word is
/// held, and none that is suspended.
pub fn card_folds(sql: &dyn Sql) -> Result<Vec<CardFold>> {
    folds(
        sql,
        &format!(
            "(r.template NOT IN {WORD_TEMPLATES}
              OR EXISTS (SELECT 1 FROM items i WHERE i.id = r.subject))
             AND NOT EXISTS (SELECT 1 FROM cardStatuses s
                             WHERE s.card = r.card AND s.status = 'suspended')"
        ),
        &[],
    )
}

/// The cards whose reviews `r` match `filter`, folded as [`refold`] does.
pub(super) fn folds(sql: &dyn Sql, filter: &str, params: &[Param]) -> Result<Vec<CardFold>> {
    let rows = sql.query(
        &format!(
            "SELECT r.id AS id, r.card AS card, r.at AS at, r.grade AS grade,
                    r.durationMs AS durationMs, r.legacy AS legacy, r.facts AS facts
             FROM cardReviews r WHERE {filter} ORDER BY r.card, r.at, r.id"
        ),
        params,
    )?;
    let settings = settings(sql)?;
    let mut out: Vec<CardFold> = Vec::new();
    for row in &rows {
        let Some(card) = CardId::parse(row.text("card")?) else {
            continue;
        };
        let review = review_from(row)?;
        if out.last().is_none_or(|fold| fold.card != card) {
            out.push(CardFold {
                card,
                steps: Vec::new(),
            });
        }
        let Some(fold) = out.last_mut() else {
            continue;
        };
        let retention = settings.retention(fold.card.template);
        let state = match fold.steps.last() {
            Some(step) => fold_one(&step.state, &review, retention)?,
            None => fold_one(&new_card_state(review.at), &review, retention)?,
        };
        fold.steps.push(Step {
            at: review.at,
            legacy: review.legacy,
            state,
        });
    }
    Ok(out)
}
