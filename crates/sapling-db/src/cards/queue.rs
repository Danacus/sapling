//! The Words deck's queue: what is owed, what is new, and in what order.

use std::collections::HashMap;

use serde::Serialize;
use ts_rs::TS;

use super::fold::folds;
use super::{CardRow, WordView, DAY_WINDOW_MS, WORD_TEMPLATES};
use crate::sql::{placeholders, Error, Param, Result, Sql};
use sapling_domain::cards::{CardId, CardStatus, Deck, Face, ReviewOrder, Template};
use sapling_domain::day::LocalDay;
use sapling_domain::types::KnowledgeItem;
use sapling_srs::{
    current_retrievability, new_card_state, preview, FsrsCardState, LEARNING, RELEARNING, REVIEW,
};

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

/// The Words deck now: the cards to show, in order, and its counts.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReviewQueue {
    /// Owed cards queued: learning steps, and reviews within the day's cap.
    pub due: f64,
    /// `due` plus what the cap held back.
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
    /// Every owed card, a review cap ignored.
    pub owed: f64,
    pub new: f64,
}

/// What a review filed: the event an undo names.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReviewFiled {
    pub review_id: String,
}

fn learning(state: &FsrsCardState) -> bool {
    matches!(state.state, LEARNING | RELEARNING)
}

/// Where a reviewed card stands in a queue now, or `None` when it is not owed.
pub fn owed(row: &CardRow, now: f64) -> Option<QueueKind> {
    match row.fsrs.state {
        _ if row.fsrs.due > now => None,
        LEARNING | RELEARNING => Some(QueueKind::Learning),
        REVIEW => Some(QueueKind::Review),
        _ => None,
    }
}

/// Learning first by due, then reviews in the deck's order, id last.
pub fn order_owed(owed: &mut [(QueueKind, &CardRow)], now: f64, order: ReviewOrder) {
    let key = |(kind, row): &(QueueKind, &CardRow)| match (kind, order) {
        (QueueKind::Learning, _) => (0, row.fsrs.due),
        (_, ReviewOrder::Weakest) => (1, current_retrievability(&row.fsrs, now)),
        (_, ReviewOrder::Strongest) => (1, -current_retrievability(&row.fsrs, now)),
        (_, ReviewOrder::Due) => (1, row.fsrs.due),
    };
    owed.sort_by(|a, b| {
        let ((group_a, at_a), (group_b, at_b)) = (key(a), key(b));
        group_a
            .cmp(&group_b)
            .then(at_a.total_cmp(&at_b))
            .then_with(|| a.1.id.id().cmp(&b.1.id.id()))
    });
}

/// How many first reviews today the deck's templates filed.
pub fn new_today(sql: &dyn Sql, deck: Deck, now: f64, day: &dyn LocalDay) -> Result<u32> {
    let mut params: Vec<Param> = deck
        .templates()
        .into_iter()
        .map(|t| Param::text(t.as_str()))
        .collect();
    let templates = placeholders(params.len());
    params.push(Param::number(now - DAY_WINDOW_MS));
    let rows = sql.query(
        &format!(
            "SELECT c.firstReviewAt AS firstReviewAt FROM cards c
             WHERE c.template IN ({templates}) AND c.firstReviewAt >= ?
               AND (c.template NOT IN {WORD_TEMPLATES}
                    OR EXISTS (SELECT 1 FROM items i WHERE i.id = c.subject))"
        ),
        &params,
    )?;
    let today = day.local_day(now);
    let mut count = 0;
    for row in &rows {
        count += u32::from(day.local_day(row.f64("firstReviewAt")?) == today);
    }
    Ok(count)
}

/// What the day's review cap has spent: today's reviews of cards in the review
/// state. Learning and relearning steps spend nothing, nor do legacy reviews,
/// which were practice answers.
fn reviews_today(sql: &dyn Sql, view: &WordView) -> Result<u32> {
    let cards = folds(
        sql,
        &format!(
            "r.template IN {WORD_TEMPLATES}
             AND EXISTS (SELECT 1 FROM items i WHERE i.id = r.subject)
             AND r.card IN (SELECT card FROM cardReviews
                            WHERE template IN {WORD_TEMPLATES} AND at >= ?)"
        ),
        &[Param::number(view.now - DAY_WINDOW_MS)],
    )?;
    let spent = cards
        .iter()
        .flat_map(|card| card.steps.windows(2))
        .filter(|pair| {
            pair[0].state.state == REVIEW && !pair[1].legacy && view.is_today(pair[1].at)
        });
    Ok(spent.count() as u32)
}

/// A new card and the stability of its word's `read` card.
type NewCard<'a> = (&'a KnowledgeItem, Template, f64);

/// The Words deck's queue over every word with its cards attached.
pub fn words_queue(sql: &dyn Sql, view: &WordView, items: &[KnowledgeItem]) -> Result<ReviewQueue> {
    let now = view.now;
    let mut due: Vec<(QueueKind, &CardRow)> = Vec::new();
    let mut new_words: Vec<NewCard> = Vec::new();
    let mut new_cards: Vec<NewCard> = Vec::new();
    let mut later: Option<f64> = None;
    for item in items {
        let Some(cards) = &item.cards else {
            continue;
        };
        for template in Template::WORD {
            let Some(memory) = cards.get(template).filter(|memory| memory.entered) else {
                continue;
            };
            let row = view.row(template, &item.id);
            // Siblings are buried: a word reviewed today shows until tomorrow
            // only the cards reviewed today, for their own learning steps.
            if cards.reviewed_today.is_some() && !row.is_some_and(|r| view.is_today(r.last_at)) {
                continue;
            }
            let Some(row) = row else {
                let card = (
                    item,
                    template,
                    cards.read.as_ref().map_or(0.0, |r| r.stability),
                );
                if template == Template::Read && memory.status != CardStatus::Active {
                    new_words.push(card);
                } else {
                    new_cards.push(card);
                }
                continue;
            };
            if let Some(kind) = owed(row, now) {
                due.push((kind, row));
            } else if learning(&row.fsrs) && view.is_today(row.fsrs.due) {
                later = Some(later.map_or(row.fsrs.due, |l| l.min(row.fsrs.due)));
            }
        }
    }
    order_owed(&mut due, now, view.settings.review_order(Deck::Words));
    let owed = due.len();
    if let Some(cap) = view.settings.reviews_per_day(Deck::Words) {
        let allowed = cap.saturating_sub(reviews_today(sql, view)?) as usize;
        let mut kept = 0;
        due.retain(|(kind, _)| {
            kept += usize::from(*kind == QueueKind::Review);
            *kind != QueueKind::Review || kept <= allowed
        });
    }

    // While the cap holds reviews back no new card is offered: a backlog must
    // not grow.
    let left = if due.len() < owed {
        0
    } else {
        let spent = new_today(sql, Deck::Words, now, view.day)?;
        view.settings.new_per_day(Deck::Words).saturating_sub(spent) as usize
    };
    new_words.sort_by(|(a, ..), (b, ..)| {
        a.introduced_at
            .total_cmp(&b.introduced_at)
            .then_with(|| a.id.cmp(&b.id))
    });
    new_cards.sort_by(|(a, ta, sa), (b, tb, sb)| {
        sb.total_cmp(sa)
            .then_with(|| a.id.cmp(&b.id))
            .then(ta.cmp(tb))
    });
    let fresh: Vec<NewCard> = new_words.into_iter().chain(new_cards).take(left).collect();

    let by_id: HashMap<&str, &KnowledgeItem> = items.iter().map(|i| (i.id.as_str(), i)).collect();
    let mut cards = Vec::new();
    for (kind, row) in &due {
        if let Some(item) = by_id.get(row.id.subject.as_str()) {
            cards.push(queued(item, row.id.template, *kind, &row.fsrs, view)?);
        }
    }
    for (item, template, _) in &fresh {
        cards.push(queued(
            item,
            *template,
            QueueKind::New,
            &new_card_state(now),
            view,
        )?);
    }
    Ok(ReviewQueue {
        due: due.len() as f64,
        owed: owed as f64,
        new: fresh.len() as f64,
        later: later.filter(|_| cards.is_empty()),
        cards,
    })
}

fn queued(
    item: &KnowledgeItem,
    template: Template,
    queue: QueueKind,
    state: &FsrsCardState,
    view: &WordView,
) -> Result<QueuedCard> {
    let spec = template.spec();
    let intervals = preview(state, view.now, view.settings.retention(template)).map_err(Error)?;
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
