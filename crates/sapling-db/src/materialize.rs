//! The merge rules: one event in, read-model rows out. Every rule is total and
//! gives the same rows whatever order the events arrive in; dedupe by event id
//! happens at the log.

use serde_json::{json, Value};

use crate::cards;
use crate::learned;
use crate::meta::{self, active_profile_id};
use crate::schema::{DDL, DERIVED_SCHEMA_VERSION, DERIVED_TABLES};
use crate::sql::{Param, Result, Row, Sql};
use sapling_challenges::STORED_TYPES;
use sapling_domain::events::{
    typed_event, ChallengeAdded, ChallengeReported, ChallengeServed, ConversationDeleted,
    EventType, ItemAdded, ItemDeleted, ItemUpdated, Payload, RawEvent, ResultOverturned, Studied,
    SyncEvent, TextAdded, TextDeleted, WordLookedUp, WordMarked, PATCHABLE_COLUMNS, PROFILE_ID,
    SCOPED_EVENT_TYPE,
};
use sapling_domain::types::{ChallengeResult, Conversation, ConversationExchange, Profile};

/// Replay order: the server's `seq`, which every device agrees on, then local
/// insertion order for what is not pushed yet.
pub const LOG_ORDER: &str = "seq IS NULL, seq, rowid";

/// Whether `event` beats the row held, by `(at, device, event id)`.
pub(crate) fn newer(event: &SyncEvent, held: Option<&Row>) -> Result<bool> {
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

/// The rules, bound to a database.
#[derive(Clone, Copy)]
pub struct Materializer<'a> {
    pub sql: &'a dyn Sql,
}

impl<'a> Materializer<'a> {
    pub fn new(sql: &'a dyn Sql) -> Materializer<'a> {
        Materializer { sql }
    }

    fn item_added(&self, p: &ItemAdded) -> Result<()> {
        if self.sql.exists(
            "SELECT 1 FROM tombstones WHERE itemId = ?",
            &[Param::text(&p.id)],
        )? {
            return Ok(());
        }
        if self
            .sql
            .exists("SELECT 1 FROM items WHERE id = ?", &[Param::text(&p.id)])?
        {
            return Ok(());
        }
        self.sql.exec(
            "INSERT INTO items (id, kind, term, meaning, romanization, notes, introducedAt)
		 VALUES (?, ?, ?, ?, ?, ?, ?)",
            &[
                Param::text(&p.id),
                Param::text(p.kind.as_str()),
                Param::text(&p.term),
                Param::text(&p.meaning),
                Param::opt_text(p.romanization.as_deref()),
                Param::opt_text(p.notes.as_deref()),
                Param::number(p.introduced_at),
            ],
        )?;
        learned::on_item_changed(self.sql, &p.id)?;

        // Patches that arrived before their item waited in the log.
        self.apply_patches(&p.id)
    }

    /// The log's rows of `kind` or scoped that this build can read and that
    /// belong to the active library, in `order`.
    fn logged(&self, kind: EventType, order: &str) -> Result<Vec<SyncEvent>> {
        let active = active_profile_id(self.sql)?;
        let rows = self.sql.query(
            &format!(
                "SELECT id, type, at, device, payload FROM events
                 WHERE type IN (?, ?) ORDER BY {order}"
            ),
            &[Param::text(kind.as_str()), Param::text(SCOPED_EVENT_TYPE)],
        )?;
        Ok(rows
            .iter()
            .filter_map(|row| typed_event(&raw_from_row(row).ok()?))
            .filter(|event| event.kind == kind && event.profile_id == active)
            .collect())
    }

    /// Applies one item's patches from the log, in fold order.
    fn apply_patches(&self, item_id: &str) -> Result<()> {
        for event in self.logged(EventType::ItemUpdated, "at, device")? {
            match &event.payload {
                Payload::ItemUpdated(patch) if patch.item_id == item_id => {
                    self.apply_patch(event.at, patch)?
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Writes the fields one patch names; the others keep whatever they hold.
    fn apply_patch(&self, at: f64, p: &ItemUpdated) -> Result<()> {
        let set = p.fields.set();
        if set.is_empty() {
            return Ok(());
        }
        let assignments: Vec<String> = set
            .iter()
            .map(|(column, _)| format!("{column} = ?"))
            .collect();
        let mut params: Vec<Param> = set.iter().map(|(_, value)| Param::text(*value)).collect();
        params.push(Param::number(at));
        params.push(Param::text(&p.item_id));
        self.sql.exec(
            &format!(
                "UPDATE items SET {}, updatedAt = ? WHERE id = ?",
                assignments.join(", ")
            ),
            &params,
        )
    }

    /// Replays an item's patches over the fields its `itemAdded` carried.
    fn refold_patches(&self, item_id: &str) -> Result<()> {
        let added = self
            .logged(EventType::ItemAdded, LOG_ORDER)?
            .into_iter()
            .find_map(|event| match event.payload {
                Payload::ItemAdded(added) if added.id == item_id => Some(added),
                _ => None,
            });
        let Some(added) = added else {
            return Ok(());
        };
        let values = [
            Some(added.term.as_str()),
            Some(added.meaning.as_str()),
            added.romanization.as_deref(),
            added.notes.as_deref(),
        ];
        let assignments = PATCHABLE_COLUMNS.map(|column| format!("{column} = ?"));
        let mut params = Vec::from(values.map(Param::opt_text));
        params.push(Param::text(item_id));
        self.sql.exec(
            &format!(
                "UPDATE items SET {}, updatedAt = 0 WHERE id = ?",
                assignments.join(", ")
            ),
            &params,
        )?;
        self.apply_patches(item_id)
    }

    fn item_updated(&self, at: f64, p: &ItemUpdated) -> Result<()> {
        // No row yet: the patch waits in the log until `itemAdded` folds it in.
        let Some(row) = self.sql.row(
            "SELECT updatedAt FROM items WHERE id = ?",
            &[Param::text(&p.item_id)],
        )?
        else {
            return Ok(());
        };
        // A tie refolds too: two devices patching in one millisecond order by
        // device, not by arrival.
        if at > row.f64("updatedAt")? {
            self.apply_patch(at, p)
        } else {
            self.refold_patches(&p.item_id)
        }
    }

    fn item_deleted(&self, p: &ItemDeleted) -> Result<()> {
        learned::on_item_changed(self.sql, &p.item_id)?;
        let id = [Param::text(&p.item_id)];
        self.sql
            .exec("INSERT OR IGNORE INTO tombstones (itemId) VALUES (?)", &id)?;
        cards::on_word_deleted(self.sql, &p.item_id)?;
        self.sql.exec("DELETE FROM items WHERE id = ?", &id)
    }

    /// A type this build cannot play is not pooled; its event stays in the log.
    fn challenge_added(&self, p: &ChallengeAdded) -> Result<()> {
        let Some(challenge) = &p.challenge else {
            return Ok(());
        };
        let named = |key: &str| challenge.get(key).and_then(Value::as_str);
        let (Some(id), Some(kind)) = (named("id"), named("type")) else {
            return Ok(());
        };
        if !STORED_TYPES.contains(&kind) {
            return Ok(());
        }
        self.sql.exec(
            "INSERT OR IGNORE INTO challenges
               (id, content, generatedAt, topic, reported, timesServed, lastServedAt)
             VALUES (?, ?, ?, ?, 0, 0, NULL)",
            &[
                Param::text(id),
                Param::text(challenge.to_string()),
                Param::number(p.generated_at),
                Param::opt_text(p.topic.as_deref()),
            ],
        )?;
        learned::on_challenge_added(self.sql, id)
    }

    fn challenge_served(&self, p: &ChallengeServed) -> Result<()> {
        self.sql.exec(
            "UPDATE challenges
			 SET timesServed = timesServed + 1, lastServedAt = max(coalesce(lastServedAt, ?), ?)
			 WHERE id = ?",
            &[
                Param::number(p.at),
                Param::number(p.at),
                Param::text(&p.challenge_id),
            ],
        )
    }

    fn challenge_reported(&self, p: &ChallengeReported) -> Result<()> {
        self.sql.exec(
            "UPDATE challenges SET reported = 1 WHERE id = ?",
            &[Param::text(&p.challenge_id)],
        )
    }

    fn result_logged(&self, id: &str, p: &ChallengeResult) -> Result<()> {
        if self
            .sql
            .exists("SELECT 1 FROM results WHERE id = ?", &[Param::text(id)])?
        {
            return Ok(());
        }
        self.sql.exec(
            "INSERT INTO results (id, challengeId, verdict, answerGiven, at, shown) VALUES (?, ?, ?, ?, ?, ?)",
            &[
                Param::text(id),
                Param::text(&p.challenge_id),
                Param::text(p.verdict.as_str()),
                Param::text(&p.answer_given),
                Param::number(p.at),
                Param::opt_text(p.shown.as_deref()),
            ],
        )?;
        learned::on_result(self.sql, id, p)
    }

    /// Should two name one answer, `correct` outranks `almost`.
    fn result_overturned(&self, p: &ResultOverturned) -> Result<()> {
        self.sql.exec(
            "INSERT INTO overturns (challengeId, answeredAt, verdict) VALUES (?, ?, ?)
             ON CONFLICT (challengeId, answeredAt) DO UPDATE SET verdict =
               CASE WHEN excluded.verdict = 'correct' THEN 'correct' ELSE verdict END",
            &[
                Param::text(&p.challenge_id),
                Param::number(p.answered_at),
                Param::text(p.verdict.as_str()),
            ],
        )?;
        learned::on_overturn(self.sql, &p.challenge_id, p.answered_at)
    }

    fn profile_updated(&self, profile_id: &str, at: f64, p: &Profile) -> Result<()> {
        let held = self.sql.row(
            "SELECT updatedAt FROM profile WHERE id = ?",
            &[Param::text(profile_id)],
        )?;
        if let Some(held) = held {
            if at < held.f64("updatedAt")? {
                return Ok(());
            }
        }
        self.sql.exec(
            "INSERT OR REPLACE INTO profile
			   (id, nativeLanguage, targetLanguage, nativeLanguageTag, targetLanguageTag,
			    level, interests, about, model, createdAt, updatedAt, aim)
			 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                Param::text(profile_id),
                Param::text(&p.native_language),
                Param::text(&p.target_language),
                Param::opt_text(p.native_language_tag.as_deref()),
                Param::opt_text(p.target_language_tag.as_deref()),
                Param::text(p.level.as_str()),
                Param::json(&p.interests)?,
                Param::opt_text(p.about.as_deref()),
                Param::text(&p.model),
                Param::number(p.created_at),
                Param::number(at),
                Param::opt_text(p.aim.map(|aim| aim.as_str())),
            ],
        )
    }

    /// The body as it came, inline or a hash: whether the object is here is a
    /// read's question (`READABLE_TEXTS`), so its arrival needs no rule.
    fn text_added(&self, p: &TextAdded) -> Result<()> {
        if self.sql.exists(
            "SELECT 1 FROM textTombstones WHERE textId = ?",
            &[Param::text(&p.id)],
        )? {
            return Ok(());
        }
        self.sql.exec(
            "INSERT OR IGNORE INTO texts (id, title, source, topic, segments, content, media, createdAt)
		 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                Param::text(&p.id),
                Param::text(&p.title),
                Param::text(p.source.as_str()),
                Param::opt_text(p.topic.as_deref()),
                Param::opt_json(p.segments.as_ref())?,
                Param::opt_text(p.content.as_deref()),
                Param::opt_json(p.media.as_ref().map(std::slice::from_ref))?,
                Param::number(p.created_at),
            ],
        )
    }

    /// The newest `value` of a text, kept in `table`; inert on a tombstone. One
    /// that lands before its text waits there and counts once the text does.
    fn last_write(
        &self,
        event: &SyncEvent,
        text_id: &str,
        table: &str,
        column: &str,
        value: Param,
    ) -> Result<()> {
        if self.sql.exists(
            "SELECT 1 FROM textTombstones WHERE textId = ?",
            &[Param::text(text_id)],
        )? {
            return Ok(());
        }
        let held = self.sql.row(
            &format!("SELECT at, device, eventId FROM {table} WHERE textId = ?"),
            &[Param::text(text_id)],
        )?;
        if !newer(event, held.as_ref())? {
            return Ok(());
        }
        self.sql.exec(
            &format!(
                "INSERT OR REPLACE INTO {table} (textId, {column}, at, device, eventId)
                 VALUES (?, ?, ?, ?, ?)"
            ),
            &[
                Param::text(text_id),
                value,
                Param::number(event.at),
                Param::text(&event.device),
                Param::text(&event.id),
            ],
        )
    }

    fn text_deleted(&self, p: &TextDeleted) -> Result<()> {
        self.buried(
            &p.text_id,
            &[
                "INSERT OR IGNORE INTO textTombstones (textId) VALUES (?)",
                "DELETE FROM textRevisions WHERE textId = ?",
                "DELETE FROM textMedia WHERE textId = ?",
                "DELETE FROM texts WHERE id = ?",
            ],
        )
    }

    fn buried(&self, id: &str, statements: &[&str]) -> Result<()> {
        for statement in statements {
            self.sql.exec(statement, &[Param::text(id)])?;
        }
        Ok(())
    }

    fn word_marked(&self, at: f64, p: &WordMarked) -> Result<()> {
        let term = p.term.trim();
        if term.is_empty() {
            return Ok(());
        }
        let held = self.sql.row(
            "SELECT updatedAt FROM wordMarks WHERE term = ?",
            &[Param::text(term)],
        )?;
        if let Some(held) = held {
            if at < held.f64("updatedAt")? {
                return Ok(());
            }
        }
        self.sql.exec(
            "INSERT OR REPLACE INTO wordMarks (term, known, updatedAt) VALUES (?, ?, ?)",
            &[Param::text(term), Param::flag(p.known), Param::number(at)],
        )
    }

    fn word_looked_up(&self, id: &str, at: f64, p: &WordLookedUp) -> Result<()> {
        let term = p.term.trim();
        if term.is_empty() {
            return Ok(());
        }
        self.sql.exec(
            "INSERT OR IGNORE INTO lookups (id, term, itemId, textId, at) VALUES (?, ?, ?, ?, ?)",
            &[
                Param::text(id),
                Param::text(term),
                Param::opt_text(p.item_id.as_deref()),
                Param::text(&p.text_id),
                Param::number(at),
            ],
        )
    }

    fn studied(&self, id: &str, at: f64, p: &Studied) -> Result<()> {
        if !(p.ms.is_finite() && p.ms > 0.0) {
            return Ok(());
        }
        self.sql.exec(
            "INSERT OR IGNORE INTO studied (id, textId, source, at, ms) VALUES (?, ?, ?, ?, ?)",
            &[
                Param::text(id),
                Param::opt_text(p.text_id.as_deref()),
                Param::text(p.source.as_str()),
                Param::number(at),
                Param::number(p.ms),
            ],
        )
    }

    fn conversation_started(&self, p: &Conversation) -> Result<()> {
        if self.sql.exists(
            "SELECT 1 FROM conversationTombstones WHERE conversationId = ?",
            &[Param::text(&p.id)],
        )? {
            return Ok(());
        }
        self.sql.exec(
            "INSERT OR IGNORE INTO conversations (id, scenario, topic, createdAt) VALUES (?, ?, ?, ?)",
            &[
                Param::text(&p.id),
                Param::json(&p.scenario)?,
                Param::opt_text(p.topic.as_deref()),
                Param::number(p.created_at),
            ],
        )
    }

    fn turn_added(&self, at: f64, p: &ConversationExchange) -> Result<()> {
        if self.sql.exists(
            "SELECT 1 FROM conversationTombstones WHERE conversationId = ?",
            &[Param::text(&p.conversation_id)],
        )? {
            return Ok(());
        }
        self.sql.exec(
            "INSERT OR IGNORE INTO conversationTurns (conversationId, idx, learner, teacher, at)
		 VALUES (?, ?, ?, ?, ?)",
            &[
                Param::text(&p.conversation_id),
                Param::number(p.index),
                Param::opt_json(p.learner.as_ref())?,
                Param::json(&p.teacher)?,
                Param::number(at),
            ],
        )
    }

    fn conversation_deleted(&self, p: &ConversationDeleted) -> Result<()> {
        self.buried(
            &p.conversation_id,
            &[
                "INSERT OR IGNORE INTO conversationTombstones (conversationId) VALUES (?)",
                "DELETE FROM conversationTurns WHERE conversationId = ?",
                "DELETE FROM conversations WHERE id = ?",
            ],
        )
    }

    /// Applies one event's merge rule. Assumes the caller has already deduped by id.
    pub fn apply_event(&self, event: &SyncEvent) -> Result<()> {
        // Every library's profile is kept, for the switcher; of the rest, only
        // the active library's.
        if let Payload::ProfileUpdated(p) = &event.payload {
            return self.profile_updated(&event.profile_id, event.at, p);
        }
        if event.profile_id != active_profile_id(self.sql)? {
            return Ok(());
        }
        match &event.payload {
            Payload::ItemAdded(p) => self.item_added(p),
            Payload::ItemReviewed(p) => cards::on_legacy_reviewed(self.sql, p),
            Payload::ReviewAmended(p) => cards::on_legacy_amended(self.sql, p),
            Payload::ItemUpdated(p) => self.item_updated(event.at, p),
            Payload::ItemDeleted(p) => self.item_deleted(p),
            Payload::ChallengeAdded(p) => self.challenge_added(p),
            Payload::ChallengeServed(p) => self.challenge_served(p),
            Payload::ChallengeReported(p) => self.challenge_reported(p),
            Payload::ResultLogged(p) => self.result_logged(&event.id, p),
            Payload::ProfileUpdated(_) => Ok(()),
            Payload::TextAdded(p) => self.text_added(p),
            Payload::TextDeleted(p) => self.text_deleted(p),
            Payload::WordMarked(p) => self.word_marked(event.at, p),
            Payload::WordLookedUp(p) => self.word_looked_up(&event.id, event.at, p),
            Payload::ConversationStarted(p) => self.conversation_started(p),
            Payload::TurnAdded(p) => self.turn_added(event.at, p),
            Payload::ConversationDeleted(p) => self.conversation_deleted(p),
            Payload::ResultOverturned(p) => self.result_overturned(p),
            Payload::Studied(p) => self.studied(&event.id, event.at, p),
            Payload::TextRevised(p) => {
                let content = Param::text(&p.content);
                self.last_write(event, &p.text_id, "textRevisions", "content", content)
            }
            Payload::TextMediaSet(p) => {
                let media = Param::json(&p.media)?;
                self.last_write(event, &p.text_id, "textMedia", "media", media)
            }
            Payload::CharacterPracticed(p) => {
                cards::on_character_practiced(self.sql, &event.id, event.at, p)
            }
            Payload::CardReviewed(p) => cards::on_reviewed(self.sql, &event.id, event.at, p),
            Payload::CardReviewUndone(p) => cards::on_undone(self.sql, p),
            Payload::CardStatusSet(p) => cards::on_status(self.sql, event, p),
            Payload::ReviewSettingsSet(p) => cards::on_settings(self.sql, event, p),
            Payload::TextbookAdded(_) | Payload::TextbookDeleted(_) => Ok(()),
        }
    }

    /// Appends one row to the log and answers whether it was new. A known id is
    /// not written again: an echo of this device's own event only stamps `seq`.
    pub(crate) fn append(&self, event: &RawEvent, seq: Option<f64>) -> Result<bool> {
        let id = Param::text(&event.id);
        let held = self.sql.row(
            "SELECT seq FROM events WHERE id = ?",
            std::slice::from_ref(&id),
        )?;
        if let Some(held) = held {
            if let (Some(seq), None) = (seq, held.opt_f64("seq")?) {
                self.sql.exec(
                    "UPDATE events SET seq = ? WHERE id = ?",
                    &[Param::number(seq), id],
                )?;
            }
            return Ok(false);
        }
        self.sql.exec(
            "INSERT INTO events (seq, id, type, at, device, payload) VALUES (?, ?, ?, ?, ?, ?)",
            &[
                Param::opt_number(seq),
                id,
                Param::text(&event.kind),
                Param::number(event.at),
                Param::text(&event.device),
                Param::text(event.payload.to_string()),
            ],
        )?;
        Ok(true)
    }

    /// Writes one event to the log and materialises it, once.
    pub fn ingest(&self, event: &SyncEvent) -> Result<()> {
        let payload = serde_json::to_value(&event.payload)?;
        let (kind, payload) = if event.profile_id == PROFILE_ID {
            (event.kind.as_str(), payload)
        } else {
            let scope = json!({
                "profileId": event.profile_id,
                "type": event.kind.as_str(),
                "payload": payload,
            });
            (SCOPED_EVENT_TYPE, scope)
        };
        let row = RawEvent {
            id: event.id.clone(),
            kind: kind.to_owned(),
            at: event.at,
            device: event.device.clone(),
            payload,
        };
        if self.append(&row, None)? {
            self.apply_event(event)?;
        }
        Ok(())
    }

    /// Writes one row from outside; one that will not type is only logged.
    pub fn ingest_raw(&self, event: &RawEvent, seq: Option<f64>) -> Result<()> {
        if self.append(event, seq)? {
            if let Some(typed) = typed_event(event) {
                self.apply_event(&typed)?;
            }
        }
        Ok(())
    }

    /// Drops every read table's rows and replays the whole log.
    pub fn rebuild(&self) -> Result<()> {
        for table in DERIVED_TABLES {
            self.sql.exec(&format!("DELETE FROM {table}"), &[])?;
        }
        // The difficulty model replays once, at the end, not answer by answer.
        learned::mark_dirty(self.sql)?;
        let rows = self.sql.query(
            &format!("SELECT id, type, at, device, payload FROM events ORDER BY {LOG_ORDER}"),
            &[],
        )?;
        for row in &rows {
            if let Some(event) = typed_event(&raw_from_row(row)?) {
                self.apply_event(&event)?;
            }
        }
        self.settle()
    }

    /// Pays the difficulty replay this run of events made owed; called before
    /// every commit that materialised something.
    pub fn settle(&self) -> Result<()> {
        learned::settle(self.sql)
    }
}

/// A log row as its envelope, payload uninterpreted.
pub fn raw_from_row(row: &Row) -> Result<RawEvent> {
    Ok(RawEvent {
        id: row.text("id")?.to_owned(),
        kind: row.text("type")?.to_owned(),
        at: row.f64("at")?,
        device: row.text("device")?.to_owned(),
        payload: row.json("payload")?,
    })
}

/// Applies the DDL. A `DERIVED_SCHEMA_VERSION` other than the stored one drops,
/// recreates and replays every read table, since `CREATE TABLE IF NOT EXISTS`
/// leaves an old shape as it was.
pub fn open_schema(sql: &dyn Sql) -> Result<()> {
    sql.exec(DDL, &[])?;
    let version = DERIVED_SCHEMA_VERSION.to_string();
    if meta::read(sql, meta::DERIVED_SCHEMA)?.as_deref() == Some(&version) {
        return Ok(());
    }
    sql.transaction(|| {
        for table in DERIVED_TABLES {
            sql.exec(&format!("DROP TABLE IF EXISTS {table}"), &[])?;
        }
        sql.exec(DDL, &[])?;
        Materializer::new(sql).rebuild()?;
        meta::write(sql, meta::DERIVED_SCHEMA, &version)
    })
}
