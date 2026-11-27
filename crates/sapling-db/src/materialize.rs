//! The merge rules: one event in, read-model rows out.
//!
//! Dedupe happens at the log ([`Materializer::ingest`]): an event whose id is
//! already in `events` is never materialised twice. Everything here is total —
//! a rule that cannot apply returns instead of failing — because the
//! alternative is an import or a sync page that stops halfway. The one thing
//! that does fail is a card the scheduler cannot fold.

use serde_json::{json, Value};

use crate::learned;
use crate::schema::{
    review_key, ACTIVE_PROFILE_KEY, DDL, DERIVED_SCHEMA_VERSION, DERIVED_TABLES, RECENT_GRADES_CAP,
};
use crate::sql::{Error, Param, Result, Row, Sql};
use crate::writing;
use sapling_domain::day::LocalDay;
use sapling_domain::events::{
    typed_event, ChallengeAdded, ChallengeReported, ChallengeServed, ConversationDeleted,
    ItemAdded, ItemDeleted, ItemReviewed, ItemUpdated, Payload, RawEvent, ResultOverturned,
    ReviewAmended, Studied, SyncEvent, TextAdded, TextDeleted, TextMediaSet, TextRevised,
    WordLookedUp, WordMarked, PATCHABLE_COLUMNS, PROFILE_ID, SCOPED_EVENT_TYPE,
};
use sapling_domain::types::{ChallengeResult, Conversation, ConversationExchange, Profile};
use sapling_srs::{new_card_state, review_card, FsrsCardState, Grade, GOOD};

// The challenge types this build knows how to play are the stored union's own
// members; an unknown type costs one skipped row and the event stays in the log
// for a later build.
use sapling_challenges::STORED_TYPES as CHALLENGE_TYPES;

/// Replay order: the backend's `seq`, then local insertion order for whatever
/// this device has not pushed yet. Not `at`: that is one device's clock, and
/// `seq` is the order every device agrees on.
pub const LOG_ORDER: &str = "seq IS NULL, seq, rowid";

/// The rules, bound to a database and a calendar.
#[derive(Clone, Copy)]
pub struct Materializer<'a> {
    pub sql: &'a dyn Sql,
    pub day: &'a dyn LocalDay,
}

struct ReviewFold {
    at: f64,
    grade: f64,
}

fn folds(rows: &[Row]) -> Result<Vec<ReviewFold>> {
    rows.iter()
        .map(|row| {
            Ok(ReviewFold {
                at: row.f64("at")?,
                grade: row.f64("grade")?,
            })
        })
        .collect()
}

/// The bulk-read aggregates every `items` row carries: `(correctCount, recentGrades)`.
fn aggregates(rows: &[ReviewFold]) -> (i64, String) {
    let correct = rows.iter().filter(|row| row.grade >= GOOD).count() as i64;
    let recent: Vec<Value> = rows
        .iter()
        .skip(rows.len().saturating_sub(RECENT_GRADES_CAP))
        .map(|row| json!({ "at": row.at, "grade": row.grade }))
        .collect();
    (correct, Value::Array(recent).to_string())
}

fn card_json(card: &FsrsCardState) -> Result<String> {
    Ok(serde_json::to_string(card)?)
}

fn parse_card(text: &str) -> Result<FsrsCardState> {
    Ok(serde_json::from_str(text)?)
}

fn scheduler_error(message: String) -> Error {
    Error(message)
}

impl<'a> Materializer<'a> {
    pub fn new(sql: &'a dyn Sql, day: &'a dyn LocalDay) -> Materializer<'a> {
        Materializer { sql, day }
    }

    fn active_profile_id(&self) -> Result<String> {
        Ok(self
            .sql
            .query(
                "SELECT value FROM meta WHERE key = ?",
                &[Param::text(ACTIVE_PROFILE_KEY)],
            )?
            .first()
            .and_then(|row| row.opt_text("value").ok().flatten().map(str::to_owned))
            .unwrap_or_else(|| PROFILE_ID.to_owned()))
    }

    fn exists(&self, sql: &str, params: &[Param]) -> Result<bool> {
        Ok(!self.sql.query(sql, params)?.is_empty())
    }

    fn write_fold(&self, item_id: &str, introduced_at: f64, rows: &[ReviewFold]) -> Result<()> {
        let mut card = new_card_state(introduced_at);
        for row in rows {
            let grade = Grade::from_f64(row.grade).map_err(scheduler_error)?;
            card = review_card(&card, grade, row.at).map_err(scheduler_error)?;
        }
        let (correct_count, recent_grades) = aggregates(rows);
        self.sql.exec(
            "UPDATE items
		 SET fsrsCard = ?, reviewCount = ?, correctCount = ?, recentGrades = ?, lastReviewedAt = ?
		 WHERE id = ?",
            &[
                Param::text(card_json(&card)?),
                Param::Integer(rows.len() as i64),
                Param::Integer(correct_count),
                Param::text(recent_grades),
                Param::opt_number(rows.last().map(|row| row.at)),
                Param::text(item_id),
            ],
        )
    }

    /// Replays an item's reviews from a fresh card. The fold order is `(at, device)`.
    fn refold(&self, item_id: &str) -> Result<()> {
        let item = self.sql.query(
            "SELECT introducedAt FROM items WHERE id = ?",
            &[Param::text(item_id)],
        )?;
        let Some(item) = item.first() else {
            return Ok(());
        };
        let rows = self.sql.query(
            "SELECT at, grade FROM reviews WHERE itemId = ? ORDER BY at, device",
            &[Param::text(item_id)],
        )?;
        self.write_fold(item_id, item.f64("introducedAt")?, &folds(&rows)?)
    }

    fn item_added(&self, p: &ItemAdded) -> Result<()> {
        if self.exists(
            "SELECT 1 FROM tombstones WHERE itemId = ?",
            &[Param::text(&p.id)],
        )? {
            return Ok(());
        }
        if self.exists("SELECT 1 FROM items WHERE id = ?", &[Param::text(&p.id)])? {
            return Ok(());
        }
        self.sql.exec(
            "INSERT INTO items (id, kind, term, meaning, romanization, notes, introducedAt, fsrsCard)
		 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                Param::text(&p.id),
                Param::text(p.kind.as_str()),
                Param::text(&p.term),
                Param::text(&p.meaning),
                Param::opt_text(p.romanization.as_deref()),
                Param::opt_text(p.notes.as_deref()),
                Param::number(p.introduced_at),
                Param::text(card_json(&new_card_state(p.introduced_at))?),
            ],
        )?;
        learned::on_item_changed(self.sql, &p.id)?;

        // Reviews that arrived before their item are kept, inert; this is where
        // they start counting.
        let rows = self.sql.query(
            "SELECT at, grade FROM reviews WHERE itemId = ? ORDER BY at, device",
            &[Param::text(&p.id)],
        )?;
        if !rows.is_empty() {
            self.write_fold(&p.id, p.introduced_at, &folds(&rows)?)?;
        }

        // Patches that arrived before their item wait in the log; this is where
        // they apply. The row was just written from the add, so no reset is needed.
        for (at, patch) in self.patches_of(&p.id)? {
            self.apply_patch(at, &patch)?;
        }
        Ok(())
    }

    fn item_reviewed(&self, p: &ItemReviewed) -> Result<()> {
        let id = review_key(&p.item_id, p.at, &p.device);
        if self.exists("SELECT 1 FROM reviews WHERE id = ?", &[Param::text(&id)])? {
            return Ok(());
        }
        self.sql.exec(
            "INSERT INTO reviews (id, itemId, at, grade, device) VALUES (?, ?, ?, ?, ?)",
            &[
                Param::text(&id),
                Param::text(&p.item_id),
                Param::number(p.at),
                Param::number(p.grade),
                Param::text(&p.device),
            ],
        )?;
        learned::on_review(self.sql, p.at)?;

        let item = self.sql.query(
            "SELECT fsrsCard, lastReviewedAt, recentGrades FROM items WHERE id = ?",
            &[Param::text(&p.item_id)],
        )?;
        let Some(item) = item.first() else {
            return Ok(());
        };

        // Strictly newest reviews fold onto the stored card; a tie refolds, because
        // two devices reviewing in the same millisecond order by device, not arrival.
        let last_reviewed_at = item.opt_f64("lastReviewedAt")?;
        if last_reviewed_at.is_none_or(|last| p.at > last) {
            let grade = Grade::from_f64(p.grade).map_err(scheduler_error)?;
            let card = review_card(&parse_card(item.text("fsrsCard")?)?, grade, p.at)
                .map_err(scheduler_error)?;
            let mut recent: Vec<Value> = serde_json::from_str(item.text("recentGrades")?)?;
            recent.push(json!({ "at": p.at, "grade": p.grade }));
            let recent = recent.split_off(recent.len().saturating_sub(RECENT_GRADES_CAP));
            self.sql.exec(
                "UPDATE items
			 SET fsrsCard = ?, reviewCount = reviewCount + 1, correctCount = correctCount + ?,
			     recentGrades = ?, lastReviewedAt = ?
			 WHERE id = ?",
                &[
                    Param::text(card_json(&card)?),
                    Param::Integer(if p.grade >= GOOD { 1 } else { 0 }),
                    Param::text(Value::Array(recent).to_string()),
                    Param::number(p.at),
                    Param::text(&p.item_id),
                ],
            )
        } else {
            self.refold(&p.item_id)
        }
    }

    fn review_amended(&self, p: &ReviewAmended) -> Result<()> {
        learned::on_review(self.sql, p.replaces.map_or(p.at, |r| r.min(p.at)))?;
        if let Some(replaces) = p.replaces {
            self.sql.exec(
                "DELETE FROM reviews WHERE id = ?",
                &[Param::text(review_key(&p.item_id, replaces, &p.device))],
            )?;
        }
        self.sql.exec(
            "INSERT OR REPLACE INTO reviews (id, itemId, at, grade, device) VALUES (?, ?, ?, ?, ?)",
            &[
                Param::text(review_key(&p.item_id, p.at, &p.device)),
                Param::text(&p.item_id),
                Param::number(p.at),
                Param::number(p.grade),
                Param::text(&p.device),
            ],
        )?;
        self.refold(&p.item_id)
    }

    /// The `itemUpdated` rows the log holds for one item, in fold order `(at, device)`.
    ///
    /// A row whose payload this build cannot read is passed over rather than
    /// failing the fold: the log keeps rows a newer build wrote, and a rule
    /// that cannot apply must return, never throw.
    fn patches_of(&self, item_id: &str) -> Result<Vec<(f64, ItemUpdated)>> {
        let active = self.active_profile_id()?;
        let rows = self.sql.query(
            "SELECT id, type, at, device, payload FROM events
		 WHERE type IN ('itemUpdated', 'profileEvent') ORDER BY at, device",
            &[],
        )?;
        Ok(rows
            .iter()
            .filter_map(|row| {
                let at = row.f64("at").ok()?;
                let event = typed_event(&raw_from_row(row).ok()?)?;
                if event.profile_id != active {
                    return None;
                }
                match event.payload {
                    Payload::ItemUpdated(p) if p.item_id == item_id => Some((at, p)),
                    _ => None,
                }
            })
            .collect())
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

    /// Replays an item's patches over the fields its `itemAdded` carried, per field.
    ///
    /// The base is the first `itemAdded` for the item *this build can read* —
    /// the log may also hold one a newer build wrote, and a fold that cannot
    /// start returns rather than failing the transaction.
    fn refold_patches(&self, item_id: &str) -> Result<()> {
        let active = self.active_profile_id()?;
        let base = self.sql.query(
            &format!(
                "SELECT id, type, at, device, payload FROM events
		 WHERE type IN ('itemAdded', 'profileEvent') ORDER BY {LOG_ORDER}"
            ),
            &[],
        )?;
        let added: Option<ItemAdded> = base
            .iter()
            .filter_map(|row| typed_event(&raw_from_row(row).ok()?))
            .find_map(|event| {
                if event.profile_id != active {
                    return None;
                }
                match event.payload {
                    Payload::ItemAdded(p) if p.id == item_id => Some(p),
                    _ => None,
                }
            });
        let Some(added) = added else {
            return Ok(());
        };
        // Same columns `ItemFields::set` patches, in the same order — see `PATCHABLE_COLUMNS`.
        let values: [Option<&str>; 4] = [
            Some(added.term.as_str()),
            Some(added.meaning.as_str()),
            added.romanization.as_deref(),
            added.notes.as_deref(),
        ];
        let assignments: Vec<String> = PATCHABLE_COLUMNS
            .iter()
            .map(|column| format!("{column} = ?"))
            .collect();
        let mut params: Vec<Param> = values.into_iter().map(Param::opt_text).collect();
        params.push(Param::text(item_id));
        self.sql.exec(
            &format!(
                "UPDATE items SET {}, updatedAt = 0 WHERE id = ?",
                assignments.join(", ")
            ),
            &params,
        )?;
        for (at, patch) in self.patches_of(item_id)? {
            self.apply_patch(at, &patch)?;
        }
        Ok(())
    }

    fn item_updated(&self, at: f64, p: &ItemUpdated) -> Result<()> {
        let row = self.sql.query(
            "SELECT updatedAt FROM items WHERE id = ?",
            &[Param::text(&p.item_id)],
        )?;
        // No row yet: the patch waits in the log, and `itemAdded` folds it in.
        let Some(row) = row.first() else {
            return Ok(());
        };
        // Strictly newest patches apply straight onto the row; a tie refolds,
        // because two devices patching in the same millisecond order by
        // device, not arrival — matching `patches_of`'s `(at, device)` order.
        if at > row.f64("updatedAt")? {
            self.apply_patch(at, p)
        } else {
            self.refold_patches(&p.item_id)
        }
    }

    fn item_deleted(&self, p: &ItemDeleted) -> Result<()> {
        learned::on_item_changed(self.sql, &p.item_id)?;
        let id = Param::text(&p.item_id);
        self.sql.exec(
            "INSERT OR IGNORE INTO tombstones (itemId) VALUES (?)",
            std::slice::from_ref(&id),
        )?;
        self.sql.exec(
            "DELETE FROM reviews WHERE itemId = ?",
            std::slice::from_ref(&id),
        )?;
        self.sql
            .exec("DELETE FROM items WHERE id = ?", std::slice::from_ref(&id))
    }

    fn challenge_added(&self, p: &ChallengeAdded) -> Result<()> {
        let Some(challenge) = p.challenge.as_ref().and_then(Value::as_object) else {
            return Ok(());
        };
        let (Some(id), Some(kind)) = (
            challenge.get("id").and_then(Value::as_str),
            challenge.get("type").and_then(Value::as_str),
        ) else {
            return Ok(());
        };
        if !CHALLENGE_TYPES.contains(&kind) {
            return Ok(());
        }
        self.sql.exec(
            "INSERT OR IGNORE INTO challenges (id, content, generatedAt, topic, reported, timesServed, lastServedAt)
		 VALUES (?, ?, ?, ?, 0, 0, NULL)",
            &[
                Param::text(id),
                Param::text(p.challenge.as_ref().unwrap_or(&Value::Null).to_string()),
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
        if self.exists("SELECT 1 FROM results WHERE id = ?", &[Param::text(id)])? {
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

    /// One overturn per answer; should two name it, `correct` outranks
    /// `almost`, so the arrival order never decides.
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
        let row = self.sql.query(
            "SELECT updatedAt FROM profile WHERE id = ?",
            &[Param::text(profile_id)],
        )?;
        if let Some(row) = row.first() {
            if at < row.f64("updatedAt")? {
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
                Param::text(serde_json::to_string(&p.interests)?),
                Param::opt_text(p.about.as_deref()),
                Param::text(&p.model),
                Param::number(p.created_at),
                Param::number(at),
                Param::opt_text(p.aim.map(|aim| aim.as_str())),
            ],
        )
    }

    /// The row records the body as it came — inline segments or a hash — and
    /// resolves nothing: whether the object is here is a read's question
    /// (`READABLE_TEXTS`), so its arrival needs no rule at all.
    fn text_added(&self, p: &TextAdded) -> Result<()> {
        if self.exists(
            "SELECT 1 FROM textTombstones WHERE textId = ?",
            &[Param::text(&p.id)],
        )? {
            return Ok(());
        }
        let media = match &p.media {
            Some(media) => Param::text(serde_json::to_string(std::slice::from_ref(media))?),
            None => Param::Null,
        };
        let segments = match &p.segments {
            Some(segments) => Param::text(serde_json::to_string(segments)?),
            None => Param::Null,
        };
        self.sql.exec(
            "INSERT OR IGNORE INTO texts (id, title, source, topic, segments, content, media, createdAt)
		 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                Param::text(&p.id),
                Param::text(&p.title),
                Param::text(p.source.as_str()),
                Param::opt_text(p.topic.as_deref()),
                segments,
                Param::opt_text(p.content.as_deref()),
                media,
                Param::number(p.created_at),
            ],
        )
    }

    /// Last write wins by `(at, device, event id)`, whichever order the
    /// revisions arrive in; a revision of a tombstoned text is inert. One that
    /// lands before its text waits in `textRevisions` and counts once it does.
    fn text_revised(&self, event: &SyncEvent, p: &TextRevised) -> Result<()> {
        self.last_write(
            event,
            &p.text_id,
            "textRevisions",
            "content",
            Param::text(&p.content),
        )
    }

    /// `text_revised`'s rule over `textMedia`: the newest set's list replaces
    /// the text's recordings, a set that lands first waits for its text.
    fn text_media_set(&self, event: &SyncEvent, p: &TextMediaSet) -> Result<()> {
        let media = Param::text(serde_json::to_string(&p.media)?);
        self.last_write(event, &p.text_id, "textMedia", "media", media)
    }

    /// Keeps `value` in `table`'s row for `text_id` if `event` is newer by
    /// `(at, device, event id)` than the one held there; inert on a tombstone.
    fn last_write(
        &self,
        event: &SyncEvent,
        text_id: &str,
        table: &str,
        column: &str,
        value: Param,
    ) -> Result<()> {
        if self.exists(
            "SELECT 1 FROM textTombstones WHERE textId = ?",
            &[Param::text(text_id)],
        )? {
            return Ok(());
        }
        let held = self.sql.query(
            &format!("SELECT at, device, eventId FROM {table} WHERE textId = ?"),
            &[Param::text(text_id)],
        )?;
        if let Some(held) = held.first() {
            let newer = event
                .at
                .total_cmp(&held.f64("at")?)
                .then_with(|| event.device.as_str().cmp(held.text("device").unwrap_or("")))
                .then_with(|| event.id.as_str().cmp(held.text("eventId").unwrap_or("")))
                .is_gt();
            if !newer {
                return Ok(());
            }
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
        let id = Param::text(&p.text_id);
        self.sql.exec(
            "INSERT OR IGNORE INTO textTombstones (textId) VALUES (?)",
            std::slice::from_ref(&id),
        )?;
        self.sql.exec(
            "DELETE FROM textRevisions WHERE textId = ?",
            std::slice::from_ref(&id),
        )?;
        self.sql.exec(
            "DELETE FROM textMedia WHERE textId = ?",
            std::slice::from_ref(&id),
        )?;
        self.sql
            .exec("DELETE FROM texts WHERE id = ?", std::slice::from_ref(&id))
    }

    fn word_marked(&self, at: f64, p: &WordMarked) -> Result<()> {
        let term = p.term.trim();
        if term.is_empty() {
            return Ok(());
        }
        let row = self.sql.query(
            "SELECT updatedAt FROM wordMarks WHERE term = ?",
            &[Param::text(term)],
        )?;
        if let Some(row) = row.first() {
            if at < row.f64("updatedAt")? {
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

    /// One span per event. A span with no positive, finite length says
    /// nothing and is skipped, so the sessions read never divides by it.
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
        if self.exists(
            "SELECT 1 FROM conversationTombstones WHERE conversationId = ?",
            &[Param::text(&p.id)],
        )? {
            return Ok(());
        }
        self.sql.exec(
            "INSERT OR IGNORE INTO conversations (id, scenario, topic, createdAt) VALUES (?, ?, ?, ?)",
            &[
                Param::text(&p.id),
                Param::text(serde_json::to_string(&p.scenario)?),
                Param::opt_text(p.topic.as_deref()),
                Param::number(p.created_at),
            ],
        )
    }

    fn turn_added(&self, at: f64, p: &ConversationExchange) -> Result<()> {
        if self.exists(
            "SELECT 1 FROM conversationTombstones WHERE conversationId = ?",
            &[Param::text(&p.conversation_id)],
        )? {
            return Ok(());
        }
        let learner = match &p.learner {
            Some(learner) => Param::text(serde_json::to_string(learner)?),
            None => Param::Null,
        };
        self.sql.exec(
            "INSERT OR IGNORE INTO conversationTurns (conversationId, idx, learner, teacher, at)
		 VALUES (?, ?, ?, ?, ?)",
            &[
                Param::text(&p.conversation_id),
                Param::number(p.index),
                learner,
                Param::text(serde_json::to_string(&p.teacher)?),
                Param::number(at),
            ],
        )
    }

    fn conversation_deleted(&self, p: &ConversationDeleted) -> Result<()> {
        let id = Param::text(&p.conversation_id);
        self.sql.exec(
            "INSERT OR IGNORE INTO conversationTombstones (conversationId) VALUES (?)",
            std::slice::from_ref(&id),
        )?;
        self.sql.exec(
            "DELETE FROM conversationTurns WHERE conversationId = ?",
            std::slice::from_ref(&id),
        )?;
        self.sql.exec(
            "DELETE FROM conversations WHERE id = ?",
            std::slice::from_ref(&id),
        )
    }

    /// Applies one event's merge rule. Assumes the caller has already deduped by id.
    pub fn apply_event(&self, event: &SyncEvent) -> Result<()> {
        // Profiles form the switcher's small global index. Everything else is
        // the read model for just this device's active language.
        if let Payload::ProfileUpdated(p) = &event.payload {
            return self.profile_updated(&event.profile_id, event.at, p);
        }
        let active = self.active_profile_id()?;
        if event.profile_id != active {
            return Ok(());
        }
        match &event.payload {
            Payload::ItemAdded(p) => self.item_added(p),
            Payload::ItemReviewed(p) => self.item_reviewed(p),
            Payload::ReviewAmended(p) => self.review_amended(p),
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
            Payload::TextRevised(p) => self.text_revised(event, p),
            Payload::TextMediaSet(p) => self.text_media_set(event, p),
            Payload::CharacterPracticed(p) => {
                writing::on_practice(self.sql, &event.id, event.at, p)
            }
            // Logged and synced for the relay's object bookkeeping; nothing
            // reads a textbook.
            Payload::TextbookAdded(_) | Payload::TextbookDeleted(_) => Ok(()),
        }
    }

    /// Appends one row to the log, once. Answers whether it was new.
    ///
    /// An id already present is not written again; a remote copy of an event
    /// this device produced only stamps the `seq` the backend gave it.
    fn append(
        &self,
        id: &str,
        kind: &str,
        at: f64,
        device: &str,
        payload: &str,
        seq: Option<f64>,
    ) -> Result<bool> {
        let existing = self
            .sql
            .query("SELECT seq FROM events WHERE id = ?", &[Param::text(id)])?;
        if let Some(existing) = existing.first() {
            if let (Some(seq), None) = (seq, existing.opt_f64("seq")?) {
                self.sql.exec(
                    "UPDATE events SET seq = ? WHERE id = ?",
                    &[Param::number(seq), Param::text(id)],
                )?;
            }
            return Ok(false);
        }
        self.sql.exec(
            "INSERT INTO events (seq, id, type, at, device, payload) VALUES (?, ?, ?, ?, ?, ?)",
            &[
                Param::opt_number(seq),
                Param::text(id),
                Param::text(kind),
                Param::number(at),
                Param::text(device),
                Param::text(payload),
            ],
        )?;
        Ok(true)
    }

    /// Writes one event to the log and materialises it, once.
    pub fn ingest(&self, event: &SyncEvent, seq: Option<f64>) -> Result<()> {
        let (kind, payload) = if event.profile_id == PROFILE_ID {
            (event.kind.as_str(), event.payload.to_json())
        } else {
            let wrapped = json!({
                "profileId": event.profile_id,
                "type": event.kind.as_str(),
                "payload": serde_json::to_value(&event.payload)?,
            });
            (SCOPED_EVENT_TYPE, wrapped.to_string())
        };
        let new = self.append(&event.id, kind, event.at, &event.device, &payload, seq)?;
        if new {
            self.apply_event(event)?;
        }
        Ok(())
    }

    /// Writes one row that arrived from outside, whatever this build makes of it.
    ///
    /// The row reaches the log either way — that is what keeps a newer build's
    /// event from being lost on the older device it passes through. Only the
    /// merge rule needs a type, so a payload that will not parse is stored as
    /// it came and applied to nothing.
    pub fn ingest_raw(&self, event: &RawEvent, seq: Option<f64>) -> Result<()> {
        let new = self.append(
            &event.id,
            &event.kind,
            event.at,
            &event.device,
            &event.payload.to_string(),
            seq,
        )?;
        if new {
            if let Some(typed) = typed_event(event) {
                self.apply_event(&typed)?;
            }
        }
        Ok(())
    }

    /// Inserts a row without materialising it — [`Materializer::rebuild`] is what applies it.
    pub fn insert_only(&self, event: &RawEvent) -> Result<()> {
        // Import is a log union, so keep the wire payload byte-for-structure.
        // In particular, a `profileEvent` must retain its scope wrapper.
        let payload = event.payload.to_string();
        self.sql.exec(
            "INSERT OR IGNORE INTO events (seq, id, type, at, device, payload) VALUES (NULL, ?, ?, ?, ?, ?)",
            &[
                Param::text(&event.id),
                Param::text(&event.kind),
                Param::number(event.at),
                Param::text(&event.device),
                Param::text(payload),
            ],
        )
    }

    /// Drops every read table's rows and replays the whole log, in [`LOG_ORDER`].
    ///
    /// A stored row whose type or payload this build cannot parse is skipped:
    /// it stays in the log for a build that can.
    pub fn rebuild(&self) -> Result<()> {
        for table in DERIVED_TABLES {
            self.sql.exec(&format!("DELETE FROM {table}"), &[])?;
        }
        // The difficulty model replays once, at the end, rather than answer by answer.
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

    /// Pays whatever replay of the difficulty model this run of events made
    /// owed (`learned.rs`). Every caller that materializes calls it before it
    /// commits.
    pub fn settle(&self) -> Result<()> {
        learned::settle(self.sql)
    }
}

/// A log row back into the envelope the log stores, payload and all.
///
/// Nothing here interprets the payload — [`typed_event`] is what a caller that
/// needs a merge rule asks next, and push and export never ask at all.
pub fn raw_from_row(row: &Row) -> Result<RawEvent> {
    Ok(RawEvent {
        id: row.text("id")?.to_owned(),
        kind: row.text("type")?.to_owned(),
        at: row.f64("at")?,
        device: row.text("device")?.to_owned(),
        payload: serde_json::from_str(row.text("payload")?)?,
    })
}

/// Applies the DDL and brings the read tables up to `DERIVED_SCHEMA_VERSION`.
///
/// `CREATE TABLE IF NOT EXISTS` leaves an existing table exactly as it was, so
/// when a derived table changes shape the version in `meta` is what notices:
/// on a mismatch every read table is dropped, recreated and replayed from the
/// log, in one transaction. A fresh database takes the same path over an empty
/// log, which is how the version row first gets written.
pub fn open_schema(sql: &dyn Sql, day: &dyn LocalDay) -> Result<()> {
    sql.exec(DDL, &[])?;
    let version = DERIVED_SCHEMA_VERSION.to_string();
    let stored = sql.query("SELECT value FROM meta WHERE key = 'derivedSchema'", &[])?;
    if let Some(row) = stored.first() {
        if row.opt_text("value")? == Some(version.as_str()) {
            return Ok(());
        }
    }

    sql.exec("BEGIN", &[])?;
    let outcome = (|| {
        for table in DERIVED_TABLES {
            sql.exec(&format!("DROP TABLE IF EXISTS {table}"), &[])?;
        }
        sql.exec(DDL, &[])?;
        Materializer::new(sql, day).rebuild()?;
        sql.exec(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('derivedSchema', ?)",
            &[Param::text(&version)],
        )
    })();
    match outcome {
        Ok(()) => sql.exec("COMMIT", &[]),
        Err(error) => {
            sql.exec("ROLLBACK", &[])?;
            Err(error)
        }
    }
}
