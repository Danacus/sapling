//! The learner's words, their cards attached to every read.

use std::collections::HashSet;

use crate::cards::WordView;
use crate::core::Core;
use crate::sql::{placeholders, texts, Param, Result, Row};
use crate::vocabulary::filled;
use sapling_domain::events::{ItemAdded, ItemDeleted, ItemFields, ItemUpdated, Payload};
use sapling_domain::types::{ItemKind, KnowledgeItem};

const ITEM_COLUMNS: &str = "id, kind, term, meaning, romanization, notes, introducedAt";

fn item_from(row: &Row, view: &WordView) -> Result<KnowledgeItem> {
    let mut item = KnowledgeItem {
        id: row.text("id")?.to_owned(),
        kind: row.named("kind", ItemKind::from_name)?,
        term: row.text("term")?.to_owned(),
        meaning: row.text("meaning")?.to_owned(),
        romanization: filled(row.opt_text("romanization")?),
        notes: filled(row.opt_text("notes")?),
        introduced_at: row.f64("introducedAt")?,
        cards: None,
    };
    item.cards = Some(view.cards(&item));
    Ok(item)
}

pub(crate) fn item_added(item: &KnowledgeItem) -> Payload {
    Payload::ItemAdded(ItemAdded {
        id: item.id.clone(),
        kind: item.kind,
        term: item.term.clone(),
        meaning: item.meaning.clone(),
        romanization: item.romanization.clone(),
        notes: item.notes.clone(),
        introduced_at: item.introduced_at,
    })
}

impl Core {
    pub fn get_all_items(&self) -> Result<Vec<KnowledgeItem>> {
        let view = WordView::load(self.sql(), self.day(), self.now(), None)?;
        self.query(&format!("SELECT {ITEM_COLUMNS} FROM items"), &[])?
            .iter()
            .map(|row| item_from(row, &view))
            .collect()
    }

    pub fn get_item(&self, id: &str) -> Result<Option<KnowledgeItem>> {
        let query = format!("SELECT {ITEM_COLUMNS} FROM items WHERE id = ?");
        let Some(row) = self.sql().row(&query, &[Param::text(id)])? else {
            return Ok(None);
        };
        let view = WordView::load(self.sql(), self.day(), self.now(), Some(id))?;
        item_from(&row, &view).map(Some)
    }

    /// A new id is an `itemAdded`, a known one an `itemUpdated`.
    pub fn upsert_items(&self, items: &[KnowledgeItem]) -> Result<()> {
        let ids: Vec<Param> = items.iter().map(|item| Param::text(&item.id)).collect();
        let query = format!(
            "SELECT id FROM items WHERE id IN ({})",
            placeholders(ids.len())
        );
        let known: HashSet<String> = texts(&self.query(&query, &ids)?, "id")?;
        let facts = items
            .iter()
            .map(|item| {
                if !known.contains(&item.id) {
                    return item_added(item);
                }
                Payload::ItemUpdated(ItemUpdated {
                    item_id: item.id.clone(),
                    fields: ItemFields {
                        term: Some(item.term.clone()),
                        meaning: Some(item.meaning.clone()),
                        // A patch keeps what it does not name, so a blank clears.
                        romanization: Some(item.romanization.clone().unwrap_or_default()),
                        notes: Some(item.notes.clone().unwrap_or_default()),
                    },
                })
            })
            .collect();
        self.commit_all(facts)
    }

    pub fn delete_item(&self, id: &str) -> Result<()> {
        self.commit(Payload::ItemDeleted(ItemDeleted {
            item_id: id.to_owned(),
        }))
    }
}
