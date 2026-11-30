//! Cards (`docs/cards.md`): each card's reviews folded into its own FSRS
//! state, its status, the review settings, and the reads over them — the
//! memory view every word read attaches and the decks' queues.
//!
//! A card's state is the fold of its reviews in `(at, id)` order under its
//! template's retention, whatever order they arrived in: the newest folds onto
//! the stored card, anything else refolds the card. Legacy facts fold here
//! too — `itemReviewed`/`reviewAmended` as `read` reviews keyed by
//! `review_key`, `characterPracticed` as `write` reviews.

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use serde_json::{json, Value};
use ts_rs::TS;

use crate::learned;
use crate::schema::review_key;
use crate::sql::{Error, Param, Result, Row, Sql};
use sapling_domain::cards::write::{next_level, Written};
use sapling_domain::cards::{
    CardId, CardMemory, CardState, CardStatus, Deck, Entry, Face, ReviewOrder, ReviewSettings,
    Template, WordCards, LEECH_LAPSES,
};
use sapling_domain::day::LocalDay;
use sapling_domain::events::{
    CardReviewUndone, CardReviewed, CardStatusSet, CharacterPracticed, ItemReviewed, ReviewAmended,
    SyncEvent,
};
use sapling_domain::types::KnowledgeItem;
use sapling_srs::{
    current_retrievability, new_card_state, preview, review_card_at, word_strength, FsrsCardState,
    Grade, LEARNING, RELEARNING, REVIEW,
};

/// The word templates as an SQL list.
pub const WORD_TEMPLATES: &str = "('read', 'recall', 'listen')";

/// How far back "today" can start: a local day is never longer than this.
const DAY_WINDOW_MS: f64 = 36.0 * 3_600_000.0;

/// The longest a review counts for, front to grade.
pub const MAX_DURATION_MS: f64 = 60_000.0;

fn scheduler(message: String) -> Error {
    Error(message)
}

/* ---- Settings ------------------------------------------------------------ */

/// The winning settings, or the defaults.
pub fn settings(sql: &dyn Sql) -> Result<ReviewSettings> {
    let rows = sql.query("SELECT settings FROM reviewSettings WHERE id = 1", &[])?;
    Ok(rows
        .first()
        .and_then(|row| serde_json::from_str(row.text("settings").ok()?).ok())
        .unwrap_or_default())
}

/// Whether `event` beats the one held, by `(at, device, event id)`.
fn newer(event: &SyncEvent, held: Option<&Row>) -> Result<bool> {
    let Some(held) = held else {
        return Ok(true);
    };
    Ok(event
        .at
        .total_cmp(&held.f64("at")?)
        .then_with(|| event.device.as_str().cmp(held.text("device").unwrap_or("")))
        .then_with(|| event.id.as_str().cmp(held.text("eventId").unwrap_or("")))
        .is_gt())
}

/// Last writer wins, whole object; a retention that moved refolds its cards.
pub fn on_settings(sql: &dyn Sql, event: &SyncEvent, p: &ReviewSettings) -> Result<()> {
    let held = sql.query(
        "SELECT at, device, eventId FROM reviewSettings WHERE id = 1",
        &[],
    )?;
    if !newer(event, held.first())? {
        return Ok(());
    }
    let before = settings(sql)?;
    sql.exec(
        "INSERT OR REPLACE INTO reviewSettings (id, settings, at, device, eventId)
         VALUES (1, ?, ?, ?, ?)",
        &[
            Param::text(serde_json::to_string(p)?),
            Param::number(event.at),
            Param::text(&event.device),
            Param::text(&event.id),
        ],
    )?;
    for template in Template::ALL {
        if before.retention(template) != p.retention(template) {
            let ids = sql.query(
                "SELECT id FROM cards WHERE template = ?",
                &[Param::text(template.as_str())],
            )?;
            for row in &ids {
                if let Some(card) = CardId::parse(row.text("id")?) {
                    refold(sql, &card)?;
                }
            }
        }
    }
    Ok(())
}

/* ---- Status --------------------------------------------------------------- */

fn tombstoned(sql: &dyn Sql, card: &CardId) -> Result<bool> {
    if card.template == Template::Write {
        return Ok(false);
    }
    Ok(!sql
        .query(
            "SELECT 1 FROM tombstones WHERE itemId = ?",
            &[Param::text(&card.subject)],
        )?
        .is_empty())
}

/// Last writer wins by `(at, device, event id)`; inert on a deleted word.
pub fn on_status(sql: &dyn Sql, event: &SyncEvent, p: &CardStatusSet) -> Result<()> {
    let Some(card) = CardId::parse(&p.card) else {
        return Ok(());
    };
    if tombstoned(sql, &card)? {
        return Ok(());
    }
    let held = sql.query(
        "SELECT at, device, eventId FROM cardStatuses WHERE card = ?",
        &[Param::text(&p.card)],
    )?;
    if !newer(event, held.first())? {
        return Ok(());
    }
    sql.exec(
        "INSERT OR REPLACE INTO cardStatuses (card, template, subject, status, at, device, eventId)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
        &[
            Param::text(&p.card),
            Param::text(card.template.as_str()),
            Param::text(&card.subject),
            Param::text(p.status.as_str()),
            Param::number(event.at),
            Param::text(&event.device),
            Param::text(&event.id),
        ],
    )
}

/* ---- Reviews -------------------------------------------------------------- */

struct Review {
    id: String,
    card: CardId,
    at: f64,
    grade: f64,
    duration_ms: f64,
    legacy: bool,
    facts: Option<Value>,
}

fn facts_of(level: u8, mistakes: u32, hinted: bool, item_id: &str, word: &str) -> Value {
    json!({ "level": level, "mistakes": mistakes, "hinted": hinted, "itemId": item_id, "word": word })
}

fn written_of(facts: &Value) -> Option<Written> {
    Some(Written {
        level: u8::try_from(facts.get("level")?.as_u64()?).ok()?,
        mistakes: u32::try_from(facts.get("mistakes")?.as_u64()?).ok()?,
        hinted: facts.get("hinted")?.as_bool()?,
    })
}

pub fn on_reviewed(sql: &dyn Sql, id: &str, at: f64, p: &CardReviewed) -> Result<()> {
    let Some(card) = p.card_id() else {
        return Ok(());
    };
    let facts = match (&p.item_id, &p.word, p.written()) {
        (Some(item_id), Some(word), Some(w)) => {
            Some(facts_of(w.level, w.mistakes, w.hinted, item_id, word))
        }
        _ => None,
    };
    insert(
        sql,
        Review {
            id: id.to_owned(),
            card,
            at,
            grade: p.grade,
            duration_ms: p.duration_ms,
            legacy: p.legacy.unwrap_or(false),
            facts,
        },
    )
}

/// `itemReviewed`: a legacy `read` review, keyed so a duplicate collapses.
pub fn on_legacy_reviewed(sql: &dyn Sql, p: &ItemReviewed) -> Result<()> {
    insert(
        sql,
        Review {
            id: review_key(&p.item_id, p.at, &p.device),
            card: CardId::new(Template::Read, &p.item_id),
            at: p.at,
            grade: p.grade,
            duration_ms: 0.0,
            legacy: true,
            facts: None,
        },
    )
}

/// `reviewAmended`: replaces the legacy review it names, then refolds.
pub fn on_legacy_amended(sql: &dyn Sql, p: &ReviewAmended) -> Result<()> {
    let card = CardId::new(Template::Read, &p.item_id);
    if tombstoned(sql, &card)? {
        return Ok(());
    }
    learned::on_review(sql, p.replaces.map_or(p.at, |r| r.min(p.at)))?;
    if let Some(replaces) = p.replaces {
        sql.exec(
            "DELETE FROM cardReviews WHERE id = ?",
            &[Param::text(review_key(&p.item_id, replaces, &p.device))],
        )?;
    }
    write_review(
        sql,
        &Review {
            id: review_key(&p.item_id, p.at, &p.device),
            card: card.clone(),
            at: p.at,
            grade: p.grade,
            duration_ms: 0.0,
            legacy: true,
            facts: None,
        },
        true,
    )?;
    refold(sql, &card)
}

/// `characterPracticed`: a `write` review graded from its facts.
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
    insert(
        sql,
        Review {
            id: id.to_owned(),
            card: CardId::new(Template::Write, &p.character),
            at,
            grade: f64::from(sapling_domain::cards::write::grade_of(written) as u8),
            duration_ms: 0.0,
            legacy: false,
            facts: Some(facts_of(p.level, p.mistakes, p.hinted, &p.item_id, &p.word)),
        },
    )
}

/// The review leaves its card's fold, and stays out if it arrives later.
pub fn on_undone(sql: &dyn Sql, p: &CardReviewUndone) -> Result<()> {
    sql.exec(
        "INSERT OR IGNORE INTO cardUndos (reviewId) VALUES (?)",
        &[Param::text(&p.review_id)],
    )?;
    sql.exec(
        "DELETE FROM reviewTime WHERE id = ?",
        &[Param::text(&p.review_id)],
    )?;
    let rows = sql.query(
        "SELECT card, template, at FROM cardReviews WHERE id = ?",
        &[Param::text(&p.review_id)],
    )?;
    let Some(row) = rows.first() else {
        return Ok(());
    };
    let Some(card) = CardId::parse(row.text("card")?) else {
        return Ok(());
    };
    if card.template != Template::Write {
        learned::on_review(sql, row.f64("at")?)?;
    }
    sql.exec(
        "DELETE FROM cardReviews WHERE id = ?",
        &[Param::text(&p.review_id)],
    )?;
    refold(sql, &card)
}

/// A deleted word takes its word cards, their reviews and statuses.
pub fn on_word_deleted(sql: &dyn Sql, item_id: &str) -> Result<()> {
    for table in ["cardReviews", "cards"] {
        sql.exec(
            &format!("DELETE FROM {table} WHERE subject = ? AND template IN {WORD_TEMPLATES}"),
            &[Param::text(item_id)],
        )?;
    }
    sql.exec(
        &format!("DELETE FROM cardStatuses WHERE subject = ? AND template IN {WORD_TEMPLATES}"),
        &[Param::text(item_id)],
    )
}

fn write_review(sql: &dyn Sql, r: &Review, replace: bool) -> Result<()> {
    let verb = if replace {
        "INSERT OR REPLACE"
    } else {
        "INSERT OR IGNORE"
    };
    sql.exec(
        &format!(
            "{verb} INTO cardReviews (id, card, template, subject, at, grade, durationMs, legacy, facts)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)"
        ),
        &[
            Param::text(&r.id),
            Param::text(r.card.id()),
            Param::text(r.card.template.as_str()),
            Param::text(&r.card.subject),
            Param::number(r.at),
            Param::number(r.grade),
            Param::number(r.duration_ms.clamp(0.0, MAX_DURATION_MS)),
            Param::flag(r.legacy),
            match &r.facts {
                Some(facts) => Param::text(facts.to_string()),
                None => Param::Null,
            },
        ],
    )
}

fn insert(sql: &dyn Sql, r: Review) -> Result<()> {
    let undone = !sql
        .query(
            "SELECT 1 FROM cardUndos WHERE reviewId = ?",
            &[Param::text(&r.id)],
        )?
        .is_empty();
    let known = !sql
        .query(
            "SELECT 1 FROM cardReviews WHERE id = ?",
            &[Param::text(&r.id)],
        )?
        .is_empty();
    if undone || known {
        return Ok(());
    }
    // Study time outlives the word: a total handed to a leaderboard must not
    // shrink, so a word-card review's minutes are kept whatever its word does.
    // A legacy review was a practice answer, already counted by `results`.
    if r.card.template != Template::Write && !r.legacy {
        sql.exec(
            "INSERT OR IGNORE INTO reviewTime (id, at, durationMs) VALUES (?, ?, ?)",
            &[
                Param::text(&r.id),
                Param::number(r.at),
                Param::number(r.duration_ms.clamp(0.0, MAX_DURATION_MS)),
            ],
        )?;
    }
    if tombstoned(sql, &r.card)? {
        return Ok(());
    }
    write_review(sql, &r, false)?;
    if r.card.template != Template::Write {
        learned::on_review(sql, r.at)?;
    }
    let card_id = r.card.id();
    let held = sql.query(
        "SELECT fsrsCard, reviews, firstReviewAt, lastReviewAt, lastReviewId FROM cards WHERE id = ?",
        &[Param::text(&card_id)],
    )?;
    let retention = settings(sql)?.retention(r.card.template);
    match held.first() {
        None => {
            let card = fold_one(&new_card_state(r.at), &r, retention)?;
            write_card(sql, &r.card, &card, 1, r.at, &r, level_after(&r))
        }
        Some(row)
            if r.at
                .total_cmp(&row.f64("lastReviewAt")?)
                .then_with(|| r.id.as_str().cmp(row.text("lastReviewId").unwrap_or("")))
                .is_gt() =>
        {
            let stored: FsrsCardState = serde_json::from_str(row.text("fsrsCard")?)?;
            let card = fold_one(&stored, &r, retention)?;
            let count = row.f64("reviews")? as i64 + 1;
            let first = row.f64("firstReviewAt")?;
            write_card(sql, &r.card, &card, count, first, &r, level_after(&r))
        }
        Some(_) => refold(sql, &r.card),
    }
}

fn fold_one(card: &FsrsCardState, r: &Review, retention: f64) -> Result<FsrsCardState> {
    let grade = Grade::from_f64(r.grade).map_err(scheduler)?;
    review_card_at(card, grade, r.at, retention).map_err(scheduler)
}

/// A `write` card's ladder level after this review; `None` for the others.
fn level_after(r: &Review) -> Option<u8> {
    if r.card.template != Template::Write {
        return None;
    }
    r.facts.as_ref().and_then(written_of).map(next_level)
}

fn write_card(
    sql: &dyn Sql,
    id: &CardId,
    card: &FsrsCardState,
    reviews: i64,
    first_at: f64,
    last: &Review,
    level: Option<u8>,
) -> Result<()> {
    sql.exec(
        "INSERT OR REPLACE INTO cards
           (id, template, subject, fsrsCard, reviews, firstReviewAt, lastReviewAt, lastReviewId, level)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            Param::text(id.id()),
            Param::text(id.template.as_str()),
            Param::text(&id.subject),
            Param::text(serde_json::to_string(card)?),
            Param::Integer(reviews),
            Param::number(first_at),
            Param::number(last.at),
            Param::text(&last.id),
            match level {
                Some(level) => Param::Integer(i64::from(level)),
                None => Param::Null,
            },
        ],
    )
}

fn review_from(row: &Row, card: &CardId) -> Result<Review> {
    Ok(Review {
        id: row.text("id")?.to_owned(),
        card: card.clone(),
        at: row.f64("at")?,
        grade: row.f64("grade")?,
        duration_ms: row.f64("durationMs")?,
        legacy: row.f64("legacy")? != 0.0,
        facts: match row.opt_text("facts")? {
            Some(facts) => Some(serde_json::from_str(facts)?),
            None => None,
        },
    })
}

/// Replays one card's reviews from a fresh card; none left removes it.
pub fn refold(sql: &dyn Sql, card: &CardId) -> Result<()> {
    let rows = sql.query(
        "SELECT id, at, grade, durationMs, legacy, facts FROM cardReviews WHERE card = ? ORDER BY at, id",
        &[Param::text(card.id())],
    )?;
    let reviews: Vec<Review> = rows
        .iter()
        .map(|row| review_from(row, card))
        .collect::<Result<_>>()?;
    let (Some(first), Some(last)) = (reviews.first(), reviews.last()) else {
        return sql.exec("DELETE FROM cards WHERE id = ?", &[Param::text(card.id())]);
    };
    let retention = settings(sql)?.retention(card.template);
    let state = replay(&reviews, retention)?
        .pop()
        .expect("one state per review");
    write_card(
        sql,
        card,
        &state,
        reviews.len() as i64,
        first.at,
        last,
        level_after(last),
    )
}

/// The state after each review, folding from a fresh card at the first.
fn replay(reviews: &[Review], retention: f64) -> Result<Vec<FsrsCardState>> {
    let Some(first) = reviews.first() else {
        return Ok(vec![]);
    };
    let mut state = new_card_state(first.at);
    let mut out = Vec::with_capacity(reviews.len());
    for r in reviews {
        state = fold_one(&state, r, retention)?;
        out.push(state.clone());
    }
    Ok(out)
}

/// One review in a card's history: when it happened, and the due time and
/// stability (days) it left the card with.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HistoryStep {
    pub at: f64,
    pub due: f64,
    pub stability: f64,
}

/// Each counted card's reviews, in `(at, id)` order and folded as [`refold`]
/// does: word cards while their word is held, `write` cards always, a card
/// currently suspended left out.
pub fn card_histories(sql: &dyn Sql) -> Result<Vec<Vec<HistoryStep>>> {
    let rows = sql.query(
        &format!(
            "SELECT r.id AS id, r.card AS card, r.at AS at, r.grade AS grade,
                    r.durationMs AS durationMs, r.legacy AS legacy, r.facts AS facts
             FROM cardReviews r
             WHERE (r.template NOT IN {WORD_TEMPLATES}
                    OR EXISTS (SELECT 1 FROM items i WHERE i.id = r.subject))
               AND NOT EXISTS (SELECT 1 FROM cardStatuses s
                               WHERE s.card = r.card AND s.status = 'suspended')
             ORDER BY r.card, r.at, r.id"
        ),
        &[],
    )?;
    let settings = settings(sql)?;
    let mut out = Vec::new();
    let mut flush = |card: Option<CardId>, reviews: &mut Vec<Review>| -> Result<()> {
        if let Some(card) = card {
            let states = replay(reviews, settings.retention(card.template))?;
            out.push(
                reviews
                    .iter()
                    .zip(states)
                    .map(|(r, s)| HistoryStep {
                        at: r.at,
                        due: s.due,
                        stability: s.stability as f64,
                    })
                    .collect(),
            );
        }
        reviews.clear();
        Ok(())
    };
    let mut current: Option<CardId> = None;
    let mut reviews = Vec::new();
    for row in &rows {
        let Some(card) = CardId::parse(row.text("card")?) else {
            continue;
        };
        if current.as_ref() != Some(&card) {
            flush(current.take(), &mut reviews)?;
            current = Some(card.clone());
        }
        reviews.push(review_from(row, &card)?);
    }
    flush(current, &mut reviews)?;
    Ok(out)
}

/* ---- The memory view ------------------------------------------------------ */

/// One `cards` row, parsed.
#[derive(Debug, Clone)]
pub struct CardRow {
    pub id: CardId,
    pub fsrs: FsrsCardState,
    pub reviews: f64,
    pub first_at: f64,
    pub last_at: f64,
    pub level: Option<u8>,
}

fn card_row(row: &Row) -> Option<CardRow> {
    Some(CardRow {
        id: CardId::parse(row.text("id").ok()?)?,
        fsrs: serde_json::from_str(row.text("fsrsCard").ok()?).ok()?,
        reviews: row.f64("reviews").ok()?,
        first_at: row.f64("firstReviewAt").ok()?,
        last_at: row.f64("lastReviewAt").ok()?,
        level: row.opt_f64("level").ok()?.map(|l| l as u8),
    })
}

/// Every card of these templates, by id; `subject` narrows to one.
pub fn card_rows(
    sql: &dyn Sql,
    templates: &str,
    subject: Option<&str>,
) -> Result<HashMap<String, CardRow>> {
    let (filter, params) = match subject {
        Some(subject) => (" AND subject = ?", vec![Param::text(subject)]),
        None => ("", vec![]),
    };
    Ok(sql
        .query(
            &format!(
                "SELECT id, fsrsCard, reviews, firstReviewAt, lastReviewAt, level FROM cards
                 WHERE template IN {templates}{filter}"
            ),
            &params,
        )?
        .iter()
        .filter_map(card_row)
        .map(|row| (row.id.id(), row))
        .collect())
}

/// Every status set, by card id; `subject` narrows to one.
pub fn statuses(
    sql: &dyn Sql,
    templates: &str,
    subject: Option<&str>,
) -> Result<HashMap<String, CardStatus>> {
    let (filter, params) = match subject {
        Some(subject) => (" AND subject = ?", vec![Param::text(subject)]),
        None => ("", vec![]),
    };
    let mut out = HashMap::new();
    for row in sql.query(
        &format!("SELECT card, status FROM cardStatuses WHERE template IN {templates}{filter}"),
        &params,
    )? {
        if let Some(status) = CardStatus::from_name(row.text("status")?) {
            out.insert(row.text("card")?.to_owned(), status);
        }
    }
    Ok(out)
}

/// One card's memory as of `now`; `rule` is whether its entry rule holds.
pub fn memory(row: Option<&CardRow>, status: CardStatus, rule: bool, now: f64) -> CardMemory {
    let reviews = row.map_or(0.0, |r| r.reviews);
    let entered =
        status != CardStatus::Suspended && (reviews > 0.0 || status == CardStatus::Active || rule);
    match row {
        Some(r) => CardMemory {
            state: CardState::of(r.fsrs.state),
            due: Some(r.fsrs.due),
            retrievability: current_retrievability(&r.fsrs, now),
            stability: f64::from(r.fsrs.stability.max(0.0)),
            strength: word_strength(&r.fsrs, now),
            reviews,
            lapses: r.fsrs.lapses as f64,
            status,
            entered,
            leech: r.fsrs.lapses as f64 >= LEECH_LAPSES,
            last_review: Some(r.last_at),
        },
        None => CardMemory {
            state: CardState::New,
            due: None,
            retrievability: 0.0,
            stability: 0.0,
            strength: 0.0,
            reviews: 0.0,
            lapses: 0.0,
            status,
            entered,
            leech: false,
            last_review: None,
        },
    }
}

/// What a word read needs to attach its cards.
pub struct WordView<'a> {
    pub settings: ReviewSettings,
    pub rows: HashMap<String, CardRow>,
    pub statuses: HashMap<String, CardStatus>,
    pub now: f64,
    pub day: &'a dyn LocalDay,
    pub today: String,
}

impl<'a> WordView<'a> {
    /// Every word's cards, or one word's.
    pub fn load(
        sql: &dyn Sql,
        day: &'a dyn LocalDay,
        now: f64,
        subject: Option<&str>,
    ) -> Result<WordView<'a>> {
        Ok(WordView {
            settings: settings(sql)?,
            rows: card_rows(sql, WORD_TEMPLATES, subject)?,
            statuses: statuses(sql, WORD_TEMPLATES, subject)?,
            now,
            day,
            today: day.local_day(now),
        })
    }

    pub fn row(&self, template: Template, item_id: &str) -> Option<&CardRow> {
        self.rows.get(&CardId::new(template, item_id).id())
    }

    fn status(&self, template: Template, item_id: &str) -> CardStatus {
        self.statuses
            .get(&CardId::new(template, item_id).id())
            .copied()
            .unwrap_or_default()
    }

    pub fn is_today(&self, at: f64) -> bool {
        self.now - at < DAY_WINDOW_MS && self.day.local_day(at) == self.today
    }

    /// A word's cards: none without a term and a meaning.
    pub fn cards(&self, item: &KnowledgeItem) -> WordCards {
        let mut out = WordCards::default();
        if item.term.trim().is_empty() || item.meaning.trim().is_empty() {
            return out;
        }
        let read_row = self.row(Template::Read, &item.id);
        let read_stability = read_row.map_or(0.0, |r| f64::from(r.fsrs.stability.max(0.0)));
        for template in Template::WORD {
            let rule = match self.settings.entry(template) {
                None => false,
                Some(Entry::Added) => true,
                Some(Entry::ReadStability(days)) | Some(Entry::AnyWordReadStability(days)) => {
                    read_row.is_some() && read_stability >= days
                }
            };
            let row = self.row(template, &item.id);
            out.set(
                template,
                memory(row, self.status(template, &item.id), rule, self.now),
            );
            if let Some(row) = row {
                if self.is_today(row.last_at) && out.reviewed_today.is_none_or(|t| row.last_at > t)
                {
                    out.reviewed_today = Some(row.last_at);
                }
            }
        }
        out
    }
}

/* ---- Queues --------------------------------------------------------------- */

/// Which part of a deck's queue a card is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum QueueKind {
    Learning,
    Review,
    New,
}

/// One card of the Words deck, ready to show.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct QueuedCard {
    pub card: String,
    pub template: Template,
    pub queue: QueueKind,
    pub item: KnowledgeItem,
    pub front: Vec<Face>,
    pub back: Vec<Face>,
    /// When each grade, Again to Easy, would make it due.
    pub intervals: Vec<f64>,
}

/// The Words deck as it stands: the cards to show now, in order, and the
/// counts the deck shows.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReviewQueue {
    /// Owed cards queued now: learning steps, and review cards within the
    /// day's cap.
    pub due: f64,
    /// Every owed card, the cap ignored: `due` plus what the cap held back.
    pub owed: f64,
    pub new: f64,
    pub cards: Vec<QueuedCard>,
    /// The next learning step due later today, when nothing else is.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub later: Option<f64>,
}

/// A deck's counts, for the Review tab.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DeckSummary {
    pub deck: Deck,
    pub due: f64,
    /// Every owed card, a review cap ignored; equal to `due` without one.
    pub owed: f64,
    pub new: f64,
}

/// What a review filed: the event an undo names.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReviewFiled {
    pub review_id: String,
}

/// Where a reviewed card stands in a queue now, or `None` when it is not owed.
pub fn owed(row: &CardRow, now: f64) -> Option<QueueKind> {
    if row.fsrs.due > now {
        return None;
    }
    match row.fsrs.state {
        LEARNING | RELEARNING => Some(QueueKind::Learning),
        REVIEW => Some(QueueKind::Review),
        _ => None,
    }
}

/// Learning first by due, then reviews in the deck's order — lowest
/// retrievability, highest, or earliest due — id last.
pub fn order_owed(owed: &mut [(QueueKind, &CardRow)], now: f64, order: ReviewOrder) {
    owed.sort_by(|(ka, a), (kb, b)| {
        let key = |k: &QueueKind, r: &CardRow| match (k, order) {
            (QueueKind::Learning, _) => (0, r.fsrs.due),
            (_, ReviewOrder::Weakest) => (1, current_retrievability(&r.fsrs, now)),
            (_, ReviewOrder::Strongest) => (1, -current_retrievability(&r.fsrs, now)),
            (_, ReviewOrder::Due) => (1, r.fsrs.due),
        };
        let ((ga, va), (gb, vb)) = (key(ka, a), key(kb, b));
        ga.cmp(&gb)
            .then(va.total_cmp(&vb))
            .then_with(|| a.id.id().cmp(&b.id.id()))
    });
}

/// How many first reviews today the deck's templates filed.
pub fn new_today(sql: &dyn Sql, deck: Deck, now: f64, view_day: &dyn LocalDay) -> Result<u32> {
    let today = view_day.local_day(now);
    let templates: Vec<Param> = deck
        .templates()
        .into_iter()
        .map(|t| Param::text(t.as_str()))
        .collect();
    let mut params = templates.clone();
    params.push(Param::number(now - DAY_WINDOW_MS));
    let rows = sql.query(
        &format!(
            "SELECT c.firstReviewAt AS firstReviewAt FROM cards c
             WHERE c.template IN ({}) AND c.firstReviewAt >= ?
               AND (c.template NOT IN {WORD_TEMPLATES}
                    OR EXISTS (SELECT 1 FROM items i WHERE i.id = c.subject))",
            vec!["?"; templates.len()].join(", ")
        ),
        &params,
    )?;
    let mut count = 0;
    for row in &rows {
        if view_day.local_day(row.f64("firstReviewAt")?) == today {
            count += 1;
        }
    }
    Ok(count)
}

/// How many reviews today the Words deck's cards took while in the review
/// state — what a daily review cap spends. Exact rather than estimated: each
/// card reviewed today is replayed from its first review (as [`refold`]
/// does), and a review counts when the state before it was `REVIEW`, so a new
/// card's learning steps and a lapse's relearning steps spend nothing, while
/// the lapse itself does. Legacy reviews were practice answers and never
/// count; an undone review has already left `cardReviews`.
pub fn reviews_today(sql: &dyn Sql, view: &WordView) -> Result<u32> {
    let rows = sql.query(
        &format!(
            "SELECT r.id AS id, r.card AS card, r.at AS at, r.grade AS grade,
                    r.durationMs AS durationMs, r.legacy AS legacy, r.facts AS facts
             FROM cardReviews r
             WHERE r.template IN {WORD_TEMPLATES}
               AND EXISTS (SELECT 1 FROM items i WHERE i.id = r.subject)
               AND r.card IN (SELECT card FROM cardReviews
                              WHERE template IN {WORD_TEMPLATES} AND at >= ?)
             ORDER BY r.card, r.at, r.id"
        ),
        &[Param::number(view.now - DAY_WINDOW_MS)],
    )?;
    let mut count = 0;
    let mut tally = |card: Option<CardId>, reviews: &mut Vec<Review>| -> Result<()> {
        if let Some(card) = card {
            let states = replay(reviews, view.settings.retention(card.template))?;
            for (i, r) in reviews.iter().enumerate() {
                let before = if i == 0 { 0 } else { states[i - 1].state };
                if before == REVIEW && !r.legacy && view.is_today(r.at) {
                    count += 1;
                }
            }
        }
        reviews.clear();
        Ok(())
    };
    let mut current: Option<CardId> = None;
    let mut reviews = Vec::new();
    for row in &rows {
        let Some(card) = CardId::parse(row.text("card")?) else {
            continue;
        };
        if current.as_ref() != Some(&card) {
            tally(current.take(), &mut reviews)?;
            current = Some(card.clone());
        }
        reviews.push(review_from(row, &card)?);
    }
    tally(current, &mut reviews)?;
    Ok(count)
}

/// The Words deck's queue over every word with its cards attached.
pub fn words_queue(sql: &dyn Sql, view: &WordView, items: &[KnowledgeItem]) -> Result<ReviewQueue> {
    let now = view.now;
    // Siblings are buried: a word reviewed today shows only the cards
    // reviewed today (their own learning steps) until tomorrow.
    let reviewed_today: HashSet<String> = view
        .rows
        .values()
        .filter(|r| view.is_today(r.last_at))
        .map(|r| r.id.id())
        .collect();
    let buried = |item: &KnowledgeItem, card: &CardId| {
        item.cards
            .as_ref()
            .is_some_and(|c| c.reviewed_today.is_some())
            && !reviewed_today.contains(&card.id())
    };

    let mut owed_cards: Vec<(QueueKind, &CardRow)> = Vec::new();
    let mut new_read: Vec<(&KnowledgeItem, Template)> = Vec::new();
    let mut new_rule: Vec<(&KnowledgeItem, Template, f64)> = Vec::new();
    let mut later: Option<f64> = None;
    let by_id: HashMap<&str, &KnowledgeItem> = items.iter().map(|i| (i.id.as_str(), i)).collect();
    for item in items {
        let Some(cards) = &item.cards else {
            continue;
        };
        for template in Template::WORD {
            let Some(memory) = cards.get(template) else {
                continue;
            };
            let id = CardId::new(template, &item.id);
            if !memory.entered || buried(item, &id) {
                continue;
            }
            match view.row(template, &item.id) {
                Some(row) => match owed(row, now) {
                    Some(kind) => owed_cards.push((kind, row)),
                    None => {
                        let learning = matches!(row.fsrs.state, LEARNING | RELEARNING);
                        if learning && view.is_today(row.fsrs.due) {
                            later = Some(later.map_or(row.fsrs.due, |l| l.min(row.fsrs.due)));
                        }
                    }
                },
                None if template == Template::Read && memory.status != CardStatus::Active => {
                    new_read.push((item, template))
                }
                None => new_rule.push((
                    item,
                    template,
                    cards.read.as_ref().map_or(0.0, |r| r.stability),
                )),
            }
        }
    }
    order_owed(
        &mut owed_cards,
        now,
        view.settings.review_order(Deck::Words),
    );
    // The daily review cap: learning steps are never held back; review cards
    // past what is left of the cap today wait, in the deck's order. While the
    // cap holds any back, no new card is offered — a backlog is not grown.
    let owed_total = owed_cards.len();
    let mut held_back = false;
    if let Some(cap) = view.settings.reviews_per_day(Deck::Words) {
        let allowed = cap.saturating_sub(reviews_today(sql, view)?) as usize;
        let mut kept = 0;
        owed_cards.retain(|(kind, _)| {
            if *kind != QueueKind::Review {
                return true;
            }
            kept += 1;
            kept <= allowed
        });
        held_back = owed_cards.len() < owed_total;
    }
    new_read.sort_by(|(a, _), (b, _)| {
        a.introduced_at
            .total_cmp(&b.introduced_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    new_rule.sort_by(|(a, ta, sa), (b, tb, sb)| {
        sb.total_cmp(sa)
            .then_with(|| a.id.cmp(&b.id))
            .then(ta.cmp(tb))
    });
    let left = if held_back {
        0
    } else {
        view.settings
            .new_per_day(Deck::Words)
            .saturating_sub(new_today(sql, Deck::Words, now, view.day)?) as usize
    };
    let fresh: Vec<(&KnowledgeItem, Template)> = new_read
        .into_iter()
        .chain(new_rule.into_iter().map(|(i, t, _)| (i, t)))
        .take(left)
        .collect();

    let mut cards = Vec::new();
    for (kind, row) in &owed_cards {
        let Some(item) = by_id.get(row.id.subject.as_str()) else {
            continue;
        };
        cards.push(queued(item, row.id.template, *kind, &row.fsrs, view)?);
    }
    for (item, template) in &fresh {
        cards.push(queued(
            item,
            *template,
            QueueKind::New,
            &new_card_state(now),
            view,
        )?);
    }
    Ok(ReviewQueue {
        due: owed_cards.len() as f64,
        owed: owed_total as f64,
        new: fresh.len() as f64,
        later: if cards.is_empty() { later } else { None },
        cards,
    })
}

fn queued(
    item: &KnowledgeItem,
    template: Template,
    queue: QueueKind,
    fsrs: &FsrsCardState,
    view: &WordView,
) -> Result<QueuedCard> {
    let spec = template.spec();
    let intervals =
        preview(fsrs, view.now, view.settings.retention(template)).map_err(scheduler)?;
    Ok(QueuedCard {
        card: CardId::new(template, &item.id).id(),
        template,
        queue,
        item: item.clone(),
        front: spec.front.to_vec(),
        back: spec.back.to_vec(),
        intervals: intervals.to_vec(),
    })
}
