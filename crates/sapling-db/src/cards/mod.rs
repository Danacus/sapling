//! Cards (`docs/cards.md`): each card's reviews folded into its own FSRS state,
//! its status, the review settings, and the Words deck's queue.

mod fold;
mod queue;
mod view;

pub use fold::{
    card_folds, on_character_practiced, on_legacy_amended, on_legacy_reviewed, on_reviewed,
    on_undone, on_word_deleted, CardFold, Step,
};
pub use queue::{
    new_today, order_owed, owed, DeckSummary, QueueKind, QueuedCard, ReviewFiled, ReviewQueue,
};
pub use view::{card_rows, statuses, CardRow, WordView};

use crate::core::Core;
use crate::materialize::newer;
use crate::sql::{Error, Param, Result, Sql};
use crate::writing;
use sapling_domain::cards::{CardId, CardStatus, Deck, GradedBy, ReviewSettings, Template};
use sapling_domain::events::{CardReviewUndone, CardReviewed, CardStatusSet, Payload, SyncEvent};

/// The word templates as an SQL list.
pub const WORD_TEMPLATES: &str = "('read', 'script', 'recall', 'listen')";

/// How far back "today" can start: a local day is never longer than this.
const DAY_WINDOW_MS: f64 = 36.0 * 3_600_000.0;

/// The longest a review counts for, front to grade.
pub const MAX_DURATION_MS: f64 = 60_000.0;

/// The settings as last written, or the defaults.
pub fn settings(sql: &dyn Sql) -> Result<ReviewSettings> {
    let row = sql.row("SELECT settings FROM reviewSettings WHERE id = 1", &[])?;
    Ok(row
        .and_then(|row| row.json("settings").ok())
        .unwrap_or_default())
}

/// A retention that moved refolds its template's cards.
pub fn on_settings(sql: &dyn Sql, event: &SyncEvent, p: &ReviewSettings) -> Result<()> {
    let held = sql.row(
        "SELECT at, device, eventId FROM reviewSettings WHERE id = 1",
        &[],
    )?;
    if !newer(event, held.as_ref())? {
        return Ok(());
    }
    let before = settings(sql)?;
    sql.exec(
        "INSERT OR REPLACE INTO reviewSettings (id, settings, at, device, eventId)
         VALUES (1, ?, ?, ?, ?)",
        &[
            Param::json(p)?,
            Param::number(event.at),
            Param::text(&event.device),
            Param::text(&event.id),
        ],
    )?;
    for template in Template::ALL {
        if before.retention(template) == p.retention(template) {
            continue;
        }
        let cards = sql.query(
            "SELECT id FROM cards WHERE template = ?",
            &[Param::text(template.as_str())],
        )?;
        for row in &cards {
            if let Some(card) = CardId::parse(row.text("id")?) {
                fold::refold(sql, &card)?;
            }
        }
    }
    Ok(())
}

/// Whether the card's word was deleted, which nothing brings back.
fn tombstoned(sql: &dyn Sql, card: &CardId) -> Result<bool> {
    Ok(card.template != Template::Write
        && sql.exists(
            "SELECT 1 FROM tombstones WHERE itemId = ?",
            &[Param::text(&card.subject)],
        )?)
}

pub fn on_status(sql: &dyn Sql, event: &SyncEvent, p: &CardStatusSet) -> Result<()> {
    let Some(card) = CardId::parse(&p.card) else {
        return Ok(());
    };
    if tombstoned(sql, &card)? {
        return Ok(());
    }
    let held = sql.row(
        "SELECT at, device, eventId FROM cardStatuses WHERE card = ?",
        &[Param::text(&p.card)],
    )?;
    if !newer(event, held.as_ref())? {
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

fn parsed(card: &str) -> Result<CardId> {
    CardId::parse(card).ok_or_else(|| Error(format!("There is no card {card}.")))
}

impl Core {
    /// Every word's cards, or one word's.
    pub(crate) fn word_view(&self, subject: Option<&str>) -> Result<WordView<'_>> {
        let chinese = self.get_profile()?.is_some_and(|p| p.learns_chinese());
        WordView::load(self.sql(), self.day(), self.now(), chinese, subject)
    }

    /// Files one learner-graded review of a word card.
    pub fn review_card(&self, card: &str, grade: f64, duration_ms: f64) -> Result<ReviewFiled> {
        let id = parsed(card)?;
        if id.template.spec().graded_by != GradedBy::Learner {
            return Err(Error("That card is graded where it is practised.".into()));
        }
        if !self.sql().exists(
            "SELECT 1 FROM items WHERE id = ? AND trim(term) <> '' AND trim(meaning) <> ''",
            &[Param::text(&id.subject)],
        )? {
            return Err(Error("That word is gone.".into()));
        }
        let review = CardReviewed::of(&id, grade, duration_ms.clamp(0.0, MAX_DURATION_MS));
        if !review.is_valid() {
            return Err(Error("A grade is 1 to 4.".into()));
        }
        self.file_review(review)
    }

    pub(crate) fn file_review(&self, review: CardReviewed) -> Result<ReviewFiled> {
        let facts = vec![(self.now(), Payload::CardReviewed(review))];
        let mut ids = self.commit_events(facts, || Ok(()))?;
        Ok(ReviewFiled {
            review_id: ids.remove(0),
        })
    }

    pub fn undo_card_review(&self, review_id: &str) -> Result<()> {
        self.commit(Payload::CardReviewUndone(CardReviewUndone {
            review_id: review_id.to_owned(),
        }))
    }

    pub fn set_card_status(&self, card: &str, status: CardStatus) -> Result<()> {
        self.commit(Payload::CardStatusSet(CardStatusSet {
            card: parsed(card)?.id(),
            status,
        }))
    }

    pub fn get_review_settings(&self) -> Result<ReviewSettings> {
        Ok(settings(self.sql())?.filled())
    }

    pub fn set_review_settings(&self, settings: &ReviewSettings) -> Result<()> {
        if !settings.is_valid() {
            return Err(Error(
                "Retention is between 0 and 1, and days and limits are not negative.".into(),
            ));
        }
        self.commit(Payload::ReviewSettingsSet(settings.clone()))
    }

    pub fn review_queue(&self) -> Result<ReviewQueue> {
        let items = self.get_all_items()?;
        let view = self.word_view(None)?;
        queue::words_queue(self.sql(), &view, &items)
    }

    pub fn review_decks(&self) -> Result<Vec<DeckSummary>> {
        let words = self.review_queue()?;
        let mut decks = vec![DeckSummary {
            deck: Deck::Words,
            due: words.due,
            owed: words.owed,
            new: words.new,
        }];
        if self.get_profile()?.is_some_and(|p| p.learns_chinese()) {
            let (cards, owed) = writing::session(self.sql(), self.day(), self.now(), None)?;
            decks.push(DeckSummary {
                deck: Deck::Writing,
                due: owed as f64,
                owed: owed as f64,
                new: (cards.len() - owed) as f64,
            });
        }
        Ok(decks)
    }
}
