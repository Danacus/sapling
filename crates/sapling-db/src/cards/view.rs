//! The memory view: what every read that hands out a word attaches to it.

use std::collections::HashMap;

use super::{settings, DAY_WINDOW_MS, WORD_TEMPLATES};
use crate::sql::{Param, Result, Row, Sql};
use sapling_domain::cards::{
    CardId, CardMemory, CardState, CardStatus, Entry, ReviewSettings, Template, WordCards,
    LEECH_LAPSES,
};
use sapling_domain::day::LocalDay;
use sapling_domain::types::KnowledgeItem;
use sapling_domain::writing::is_han;
use sapling_srs::{current_retrievability, word_strength, FsrsCardState};

/// One `cards` row, parsed.
#[derive(Debug, Clone)]
pub struct CardRow {
    pub id: CardId,
    pub fsrs: FsrsCardState,
    pub reviews: f64,
    pub last_at: f64,
    pub level: Option<u8>,
}

fn card_row(row: &Row) -> Option<CardRow> {
    Some(CardRow {
        id: CardId::parse(row.text("id").ok()?)?,
        fsrs: row.json("fsrsCard").ok()?,
        reviews: row.f64("reviews").ok()?,
        last_at: row.f64("lastReviewAt").ok()?,
        level: row.opt_f64("level").ok()?.map(|l| l as u8),
    })
}

/// The rows of `table` for these templates, or one subject's of them.
fn of_templates(
    sql: &dyn Sql,
    query: &str,
    templates: &str,
    subject: Option<&str>,
) -> Result<Vec<Row>> {
    let query = format!("{query} WHERE template IN {templates}");
    match subject {
        Some(subject) => sql.query(&format!("{query} AND subject = ?"), &[Param::text(subject)]),
        None => sql.query(&query, &[]),
    }
}

/// Every card of these templates, by id; `subject` narrows to one.
pub fn card_rows(
    sql: &dyn Sql,
    templates: &str,
    subject: Option<&str>,
) -> Result<HashMap<String, CardRow>> {
    let query = "SELECT id, fsrsCard, reviews, lastReviewAt, level FROM cards";
    Ok(of_templates(sql, query, templates, subject)?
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
    let query = "SELECT card, status FROM cardStatuses";
    let mut out = HashMap::new();
    for row in of_templates(sql, query, templates, subject)? {
        if let Some(status) = CardStatus::from_name(row.text("status")?) {
            out.insert(row.text("card")?.to_owned(), status);
        }
    }
    Ok(out)
}

/// One card's memory as of `now`; `rule` is whether its entry rule holds.
fn memory(row: Option<&CardRow>, status: CardStatus, rule: bool, now: f64) -> CardMemory {
    let reviews = row.map_or(0.0, |r| r.reviews);
    let entered =
        status != CardStatus::Suspended && (reviews > 0.0 || status == CardStatus::Active || rule);
    let new = CardMemory {
        state: CardState::New,
        due: None,
        retrievability: 0.0,
        stability: 0.0,
        strength: 0.0,
        reviews,
        lapses: 0.0,
        status,
        entered,
        leech: false,
        last_review: None,
    };
    let Some(row) = row else {
        return new;
    };
    let lapses = row.fsrs.lapses as f64;
    CardMemory {
        state: CardState::of(row.fsrs.state),
        due: Some(row.fsrs.due),
        retrievability: current_retrievability(&row.fsrs, now),
        stability: f64::from(row.fsrs.stability.max(0.0)),
        strength: word_strength(&row.fsrs, now),
        lapses,
        leech: lapses >= LEECH_LAPSES,
        last_review: Some(row.last_at),
        ..new
    }
}

/// What a word read needs to attach its cards.
pub struct WordView<'a> {
    pub settings: ReviewSettings,
    pub now: f64,
    pub day: &'a dyn LocalDay,
    /// The device can romanize a term that stores no reading.
    chinese: bool,
    rows: HashMap<String, CardRow>,
    statuses: HashMap<String, CardStatus>,
    today: String,
}

impl<'a> WordView<'a> {
    /// Every word's cards, or one word's.
    pub fn load(
        sql: &dyn Sql,
        day: &'a dyn LocalDay,
        now: f64,
        chinese: bool,
        subject: Option<&str>,
    ) -> Result<WordView<'a>> {
        Ok(WordView {
            settings: settings(sql)?,
            rows: card_rows(sql, WORD_TEMPLATES, subject)?,
            statuses: statuses(sql, WORD_TEMPLATES, subject)?,
            now,
            day,
            chinese,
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

    /// Whether a face can show the word's reading, so that hiding it is a
    /// skill of its own.
    fn has_reading(&self, item: &KnowledgeItem) -> bool {
        item.romanization
            .as_deref()
            .is_some_and(|reading| !reading.trim().is_empty())
            || (self.chinese && item.term.chars().any(is_han))
    }

    /// A word's cards: none without a term and a meaning.
    pub fn cards(&self, item: &KnowledgeItem) -> WordCards {
        let mut out = WordCards::default();
        if item.term.trim().is_empty() || item.meaning.trim().is_empty() {
            return out;
        }
        let read = self.row(Template::Read, &item.id);
        for template in Template::WORD {
            let rule = match self.settings.entry(template) {
                None => false,
                Some(Entry::Added) => true,
                Some(Entry::ReadStability(days) | Entry::AnyWordReadStability(days)) => {
                    read.is_some_and(|r| f64::from(r.fsrs.stability.max(0.0)) >= days)
                }
            };
            let row = self.row(template, &item.id);
            if template == Template::Script && row.is_none() && !self.has_reading(item) {
                continue;
            }
            let status = self.status(template, &item.id);
            out.set(template, memory(row, status, rule, self.now));
            if let Some(at) = row.map(|r| r.last_at).filter(|&at| self.is_today(at)) {
                out.reviewed_today = Some(out.reviewed_today.map_or(at, |t| t.max(at)));
            }
        }
        out
    }
}
