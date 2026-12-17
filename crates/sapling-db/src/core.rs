//! The backend, implemented: every `Backend` method as one synchronous pass
//! over SQLite.
//!
//! Every write is an event: `commit` mints an envelope and hands it to the
//! materializer's `ingest`, so there is no row-then-event pair to keep in
//! agreement. Each method is one transaction.
//!
//! Four runtime facts arrive here as arguments, because a crate has none of
//! them: the device id (a
//! `localStorage` fact), the clock, an id generator (`crypto.randomUUID`), and
//! the calendar ([`LocalDay`]). A host supplies all four; the golden fixtures
//! pin them.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::de::value::{Error as EnumError, StrDeserializer};
use serde::de::IntoDeserializer;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::cards::{
    self, DeckSummary, ReviewFiled, ReviewQueue, WordView, MAX_DURATION_MS, WORD_TEMPLATES,
};
use crate::clips;
use crate::materialize::{open_schema, raw_from_row, Materializer, LOG_ORDER};
use crate::schema::{ACTIVE_PROFILE_KEY, DERIVED_TABLES, MISSING_OBJECTS, READABLE_TEXTS};
use crate::sql::{Error, Param, Result, Row, Sql};
use crate::writing::{self, WritingCard, WritingCharacter, WritingPractice};
use sapling_challenges::local::CueCandidate;
use sapling_challenges::ratings::StoredRating;
use sapling_challenges::text::find_word;
use sapling_domain::cards::write::{self, Written};
use sapling_domain::cards::{CardId, CardStatus, Deck, GradedBy, ReviewSettings, Template};
use sapling_domain::day::LocalDay;
use sapling_domain::events::{
    parse_envelope, CardReviewUndone, CardReviewed, CardStatusSet, ChallengeAdded,
    ChallengeReported, ChallengeServed, ConversationDeleted, EventType, ItemAdded, ItemDeleted,
    ItemFields, ItemUpdated, Payload, RawEvent, ResultOverturned, Studied, SyncEvent, TextAdded,
    TextDeleted, TextMediaSet, WordLookedUp, WordMarked, PROFILE_ID,
};
use sapling_domain::objects::{object_refs, ContentObject, TextContent, MAX_OBJECT_BYTES};
use sapling_domain::types::{
    valid_media, ChallengeResult, Conversation, ConversationDetail, ConversationExchange,
    ConversationLearnerTurn, ConversationOutcome, ConversationSummary, ConversationTeacherTurn,
    DailyActivity, DeckDay, HistoryEntry, KnowledgeItem, Profile, ReadingMedia, ReadingText,
    StudyMode, StudySession, StudySource, Verdict,
};

/// Envelope version `export_data` writes: v4 is v3's log plus the content
/// objects its events reference (`docs/content-objects.md` §6).
pub const EXPORT_VERSION: f64 = 4.0;

/// Envelope versions that carry the log, and so are unioned in: v3 (the log
/// alone) and v4 (the log and its objects).
const LOG_IMPORT_VERSIONS: [f64; 2] = [3.0, 4.0];

/// Envelope versions that predate the log and replace the item list wholesale.
const LEGACY_IMPORT_VERSIONS: [f64; 2] = [1.0, 2.0];

const PULL_CURSOR_KEY: &str = "pullCursor";

/// The relay room (`sapling-sync`'s `room_key`) the pull cursor and the
/// events' `seq` stamps are positions in.
const SYNC_ROOM_KEY: &str = "syncRoom";

/// The columns a word is read from.
const ITEM_COLUMNS: &str = "id, kind, term, meaning, romanization, notes, introducedAt";

/// Shape of the JSON `exportData` produces: the whole log, in log order, and
/// every content object some exported event references, hash → bytes. An
/// object referenced but not held here is simply absent — sync fetches it
/// later, exactly as it would for a device that imported none.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExportEnvelope {
    pub version: f64,
    pub exported_at: f64,
    pub events: Vec<RawEvent>,
    #[ts(type = "Record<string, string>")]
    pub objects: BTreeMap<String, String>,
}

/// One language library available to this device, as the language switcher
/// lists it. The full active profile still comes through `getProfile`; this
/// read stays deliberately small.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LanguageProfile {
    pub id: String,
    pub native_language: String,
    pub target_language: String,
    pub active: bool,
}

/// One subtitle cue of an imported YouTube text: a word heard in a real
/// recording, as `clipsFor` finds it. `start`/`end` are the cue's milliseconds.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Clip {
    pub text_id: String,
    pub title: String,
    pub video_id: String,
    pub start: f64,
    pub end: f64,
    pub text: String,
}

/// Conversation turns at most this far apart are one run of speaking.
const OUTPUT_GAP_MS: f64 = 5.0 * 60_000.0;

/// What a run of turns is credited beyond its first-to-last span: the last
/// turn took the learner some time to compose too.
const OUTPUT_TAIL_MS: f64 = 60_000.0;

const HOUR_MS: f64 = 3_600_000.0;

/// One `(mode, local hour)` bucket while `study_sessions` folds it.
#[derive(Default)]
struct Bucket {
    at: Option<f64>,
    ms: f64,
    /// Answers for practice, words added for words, characters for writing,
    /// word-card reviews for review.
    count: f64,
}

impl Bucket {
    fn touch(&mut self, at: f64) {
        self.at = Some(self.at.map_or(at, |first| first.min(at)));
    }
}

/// Minutes to one decimal, as a leaderboard shows them.
fn minutes_of(ms: f64) -> f64 {
    (ms / 6_000.0).round() / 10.0
}

/// How many cues SQL's substring prefilter hands `clips_for` to rank. Bounded
/// so a common word in a long library stays cheap; a few hundred is plenty to
/// find several good ones.
const CLIP_CANDIDATES: i64 = 300;

/// How many cues `cues_for` hands the local builder per word.
const CUES_PER_WORD: usize = 30;

/// Trimmed, lowercased, blanks dropped.
fn lowered(terms: &[String]) -> Vec<String> {
    terms
        .iter()
        .map(|term| term.trim().to_lowercase())
        .filter(|term| !term.is_empty())
        .collect()
}

/// The backend over an open, schema-applied database.
pub struct Core {
    sql: Box<dyn Sql>,
    device_id: String,
    clock: Box<dyn Fn() -> f64>,
    ids: Box<dyn Fn() -> String>,
    day: Box<dyn LocalDay>,
}

/* -------------------------------------------------------------------------- */
/* Row assembly                                                                */
/* -------------------------------------------------------------------------- */

fn parse_json<T: for<'de> serde::Deserialize<'de>>(text: &str) -> Result<T> {
    Ok(serde_json::from_str(text)?)
}

/// A column that holds one of a closed set of names — `kind`, `verdict`,
/// `source`, `level` — read straight off the borrowed text.
///
/// The stored string *is* the variant name, so quoting it into JSON and parsing
/// the quotes back off (which is what this did, once per row) allocated twice to
/// arrive where serde already was. An unknown name is still the error zod's
/// `z.enum` gave.
fn parse_enum<T: for<'de> serde::Deserialize<'de>>(text: &str) -> Result<T> {
    let name: StrDeserializer<'_, EnumError> = text.into_deserializer();
    T::deserialize(name).map_err(|error| Error(error.to_string()))
}

/// One item row; its cards are attached by the caller.
fn item_from(row: &Row) -> Result<KnowledgeItem> {
    Ok(KnowledgeItem {
        id: row.text("id")?.to_owned(),
        kind: parse_enum(row.text("kind")?)?,
        term: row.text("term")?.to_owned(),
        meaning: row.text("meaning")?.to_owned(),
        romanization: row.opt_text("romanization")?.map(str::to_owned),
        notes: row.opt_text("notes")?.map(str::to_owned),
        introduced_at: row.f64("introducedAt")?,
        cards: None,
    })
}

/// A v1/v2 export's item: the item and the history it carried.
#[derive(Deserialize)]
struct LegacyItem {
    #[serde(flatten)]
    item: KnowledgeItem,
    #[serde(default)]
    history: Vec<HistoryEntry>,
}

/// `ChallengeRow`: the stored `Challenge` plus its pool bookkeeping, as one object.
fn challenge_row_from(row: &Row) -> Result<Value> {
    let mut content: Map<String, Value> = parse_json(row.text("content")?)?;
    content.insert("generatedAt".into(), number(row.f64("generatedAt")?));
    content.insert("timesServed".into(), number(row.f64("timesServed")?));
    content.insert(
        "lastServedAt".into(),
        row.opt_f64("lastServedAt")?
            .map(number)
            .unwrap_or(Value::Null),
    );
    content.insert("reported".into(), Value::Bool(row.f64("reported")? == 1.0));
    if let Some(topic) = row.opt_text("topic")? {
        content.insert("topic".into(), Value::String(topic.to_owned()));
    }
    Ok(Value::Object(content))
}

fn number(x: f64) -> Value {
    serde_json::Number::from_f64(x)
        .map(Value::Number)
        .unwrap_or(Value::Null)
}

fn result_from(row: &Row) -> Result<ChallengeResult> {
    Ok(ChallengeResult {
        challenge_id: row.text("challengeId")?.to_owned(),
        verdict: parse_enum(row.text("verdict")?)?,
        answer_given: row.text("answerGiven")?.to_owned(),
        at: row.f64("at")?,
        shown: row.opt_text("shown")?.map(str::to_owned),
    })
}

/// A [`READABLE_TEXTS`] row's YouTube video id, from its list of recordings.
const YOUTUBE_ID: &str = "(SELECT json_extract(m.value, '$.videoId') FROM json_each(t.media) m
   WHERE json_extract(m.value, '$.kind') = 'youtube' LIMIT 1)";

const TWO_OF_A_KIND: &str = "A text holds one YouTube link and one file at most.";

/// One row of [`READABLE_TEXTS`], body resolved.
fn text_from(row: &Row) -> Result<ReadingText> {
    Ok(ReadingText {
        id: row.text("id")?.to_owned(),
        title: row.text("title")?.to_owned(),
        source: parse_enum(row.text("source")?)?,
        topic: row.opt_text("topic")?.map(str::to_owned),
        segments: parse_json(row.text("segments")?)?,
        media: match row.opt_text("media")? {
            Some(media) => parse_json(media)?,
            None => Vec::new(),
        },
        created_at: row.f64("createdAt")?,
    })
}

/// Whether an object that arrived from outside may be kept: its name verifies
/// against its bytes, and the bytes are JSON. The one test every ingress the
/// core owns applies — `put_objects` per object, a v4 import for the file.
fn acceptable(object: &ContentObject) -> bool {
    object.verifies() && serde_json::from_str::<Value>(&object.bytes).is_ok()
}

/// A v4 file's `objects` map, every entry [`acceptable`], or the error that
/// refuses the whole file. An absent map is an empty one: a file whose events
/// reference nothing has nothing to carry.
fn exported_objects(objects: Option<&Value>) -> Result<Vec<ContentObject>> {
    let map = match objects {
        None => return Ok(Vec::new()),
        Some(Value::Object(map)) => map,
        Some(_) => return Err(Error("Import failed: malformed content objects.".into())),
    };
    map.iter()
        .map(|(hash, bytes)| {
            let object = ContentObject {
                hash: hash.clone(),
                bytes: bytes.as_str().map(str::to_owned).unwrap_or_default(),
            };
            if bytes.is_string() && acceptable(&object) {
                Ok(object)
            } else {
                Err(Error(format!(
                    "Import failed: the content object {hash} does not match its name, so the file \
                     is damaged and nothing was imported."
                )))
            }
        })
        .collect()
}

fn conversation_from(row: &Row) -> Result<Conversation> {
    Ok(Conversation {
        id: row.text("id")?.to_owned(),
        scenario: parse_json(row.text("scenario")?)?,
        topic: row.opt_text("topic")?.map(str::to_owned),
        created_at: row.f64("createdAt")?,
    })
}

fn item_added_fact(item: &KnowledgeItem) -> Payload {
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

/// A usable `seq` off a row, even one too malformed to parse as an event.
fn seq_of(raw: &Value) -> Option<f64> {
    let seq = raw.as_object()?.get("seq")?.as_f64()?;
    (seq.fract() == 0.0 && seq > 0.0).then_some(seq)
}

/// `Number.parseInt(value, 10)`: the leading integer, or nothing.
fn parse_int(text: &str) -> Option<f64> {
    let text = text.trim_start();
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, text.strip_prefix('+').unwrap_or(text)),
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<f64>().ok().map(|n| sign * n)
}

fn placeholders(count: usize) -> String {
    vec!["?"; count].join(", ")
}

/* -------------------------------------------------------------------------- */
/* The core                                                                    */
/* -------------------------------------------------------------------------- */

impl Core {
    /// Wraps a database whose schema is already applied — see [`Core::open`].
    pub fn new(
        sql: Box<dyn Sql>,
        device_id: impl Into<String>,
        clock: impl Fn() -> f64 + 'static,
        ids: impl Fn() -> String + 'static,
        day: impl LocalDay + 'static,
    ) -> Core {
        Core {
            sql,
            device_id: device_id.into(),
            clock: Box::new(clock),
            ids: Box::new(ids),
            day: Box::new(day),
        }
    }

    /// Applies the schema (replaying the log if the read tables are stale) and wraps the database.
    pub fn open(
        sql: Box<dyn Sql>,
        device_id: impl Into<String>,
        clock: impl Fn() -> f64 + 'static,
        ids: impl Fn() -> String + 'static,
        day: impl LocalDay + 'static,
    ) -> Result<Core> {
        open_schema(&*sql, &day)?;
        Ok(Core::new(sql, device_id, clock, ids, day))
    }

    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    fn materializer(&self) -> Materializer<'_> {
        Materializer::new(&*self.sql, &*self.day)
    }

    /// Runs `body` in one transaction; an error rolls the whole thing back.
    fn transaction<T>(&self, body: impl FnOnce() -> Result<T>) -> Result<T> {
        self.sql.exec("BEGIN", &[])?;
        match body() {
            Ok(value) => {
                self.sql.exec("COMMIT", &[])?;
                Ok(value)
            }
            Err(error) => {
                self.sql.exec("ROLLBACK", &[])?;
                Err(error)
            }
        }
    }

    /// Appends a run of local facts that belong to one action and materialises them — one transaction.
    pub fn commit_all(&self, facts: Vec<Payload>) -> Result<()> {
        self.commit_all_at((self.clock)(), facts)
    }

    /// [`Core::commit_all`] with the envelope `at` named rather than read off
    /// the clock — for a fact written after the moment it describes began.
    fn commit_all_at(&self, at: f64, facts: Vec<Payload>) -> Result<()> {
        if facts.is_empty() {
            return Ok(());
        }
        self.commit_with(at, facts, || Ok(()))
    }

    /// [`Core::commit_all_at`] with `before` run first inside the same
    /// transaction — for a write that is not an event but must land with one
    /// (a new text's object).
    fn commit_with(
        &self,
        at: f64,
        facts: Vec<Payload>,
        before: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let events = facts
            .into_iter()
            .map(|payload| (at, (self.ids)(), payload))
            .collect();
        self.commit_events(events, before)
    }

    /// Facts each with its own `at` and event id, materialised in one transaction.
    fn commit_events(
        &self,
        events: Vec<(f64, String, Payload)>,
        before: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let profile_id = self.active_profile_id()?;
        self.transaction(|| {
            before()?;
            let m = self.materializer();
            for (at, id, payload) in events {
                let event = SyncEvent {
                    id,
                    kind: payload.kind(),
                    at,
                    device: self.device_id.clone(),
                    profile_id: profile_id.clone(),
                    payload,
                };
                m.ingest(&event, None)?;
            }
            m.settle()
        })
    }

    /// Appends one local fact and materialises it.
    pub fn commit(&self, fact: Payload) -> Result<()> {
        self.commit_all(vec![fact])
    }

    /// A raw read, for tests that inspect a table the protocol does not expose.
    pub fn query(&self, sql: &str, params: &[Param]) -> Result<Vec<Row>> {
        self.sql.query(sql, params)
    }

    /* ---- Profile ------------------------------------------------------ */

    fn active_profile_id(&self) -> Result<String> {
        let rows = self.sql.query(
            "SELECT value FROM meta WHERE key = ?",
            &[Param::text(ACTIVE_PROFILE_KEY)],
        )?;
        Ok(rows
            .first()
            .and_then(|row| row.opt_text("value").ok().flatten())
            .unwrap_or(PROFILE_ID)
            .to_owned())
    }

    pub fn list_profiles(&self) -> Result<Vec<LanguageProfile>> {
        let active = self.active_profile_id()?;
        self.sql
            .query(
                "SELECT id, nativeLanguage, targetLanguage FROM profile ORDER BY createdAt, id",
                &[],
            )?
            .iter()
            .map(|row| {
                Ok(LanguageProfile {
                    id: row.text("id")?.to_owned(),
                    native_language: row.text("nativeLanguage")?.to_owned(),
                    target_language: row.text("targetLanguage")?.to_owned(),
                    active: row.text("id")? == active,
                })
            })
            .collect()
    }

    pub fn create_profile(&self, profile: &Profile) -> Result<String> {
        let id = (self.ids)();
        let at = (self.clock)();
        self.transaction(|| {
            self.sql.exec(
                "INSERT INTO meta (key, value) VALUES (?, ?)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                &[Param::text(ACTIVE_PROFILE_KEY), Param::text(&id)],
            )?;
            let m = self.materializer();
            m.rebuild()?;
            m.ingest(
                &SyncEvent {
                    id: (self.ids)(),
                    kind: EventType::ProfileUpdated,
                    at,
                    device: self.device_id.clone(),
                    profile_id: id.clone(),
                    payload: Payload::ProfileUpdated(profile.clone()),
                },
                None,
            )?;
            Ok(())
        })?;
        Ok(id)
    }

    pub fn set_active_profile(&self, id: &str) -> Result<()> {
        if !self
            .sql
            .query("SELECT 1 FROM profile WHERE id = ?", &[Param::text(id)])?
            .is_empty()
        {
            return self.transaction(|| {
                self.sql.exec(
                    "INSERT INTO meta (key, value) VALUES (?, ?)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    &[Param::text(ACTIVE_PROFILE_KEY), Param::text(id)],
                )?;
                self.materializer().rebuild()
            });
        }
        Err(Error("That language profile does not exist.".into()))
    }

    pub fn get_profile(&self) -> Result<Option<Profile>> {
        let profile_id = self.active_profile_id()?;
        let rows = self.sql.query(
            "SELECT * FROM profile WHERE id = ?",
            &[Param::text(&profile_id)],
        )?;
        let Some(row) = rows.first() else {
            return Ok(None);
        };
        Ok(Some(Profile {
            native_language: row.text("nativeLanguage")?.to_owned(),
            target_language: row.text("targetLanguage")?.to_owned(),
            native_language_tag: row.opt_text("nativeLanguageTag")?.map(str::to_owned),
            target_language_tag: row.opt_text("targetLanguageTag")?.map(str::to_owned),
            level: parse_enum(row.text("level")?)?,
            interests: parse_json(row.text("interests")?)?,
            about: row.opt_text("about")?.map(str::to_owned),
            model: row.text("model")?.to_owned(),
            created_at: row.f64("createdAt")?,
            aim: match row.opt_text("aim")? {
                Some(aim) => Some(parse_enum(aim)?),
                None => None,
            },
        }))
    }

    pub fn save_profile(&self, profile: &Profile) -> Result<()> {
        self.commit(Payload::ProfileUpdated(profile.clone()))
    }

    /* ---- Knowledge items --------------------------------------------- */

    /// Every item, its cards attached.
    ///
    /// The clock is read once for the whole batch, so every card's numbers
    /// are taken at the same instant.
    pub fn get_all_items(&self) -> Result<Vec<KnowledgeItem>> {
        let view = WordView::load(&*self.sql, &*self.day, (self.clock)(), None)?;
        self.sql
            .query(&format!("SELECT {ITEM_COLUMNS} FROM items"), &[])?
            .iter()
            .map(|row| {
                let mut item = item_from(row)?;
                item.cards = Some(view.cards(&item));
                Ok(item)
            })
            .collect()
    }

    /// One item, its cards attached.
    pub fn get_item(&self, id: &str) -> Result<Option<KnowledgeItem>> {
        let rows = self.sql.query(
            &format!("SELECT {ITEM_COLUMNS} FROM items WHERE id = ?"),
            &[Param::text(id)],
        )?;
        let Some(row) = rows.first() else {
            return Ok(None);
        };
        let view = WordView::load(&*self.sql, &*self.day, (self.clock)(), Some(id))?;
        let mut item = item_from(row)?;
        item.cards = Some(view.cards(&item));
        Ok(Some(item))
    }

    /// Inserts or replaces items by id: a new id emits `itemAdded`, a known one `itemUpdated`.
    pub fn upsert_items(&self, items: &[KnowledgeItem]) -> Result<()> {
        if items.is_empty() {
            return Ok(());
        }
        let ids: Vec<Param> = items.iter().map(|item| Param::text(&item.id)).collect();
        // A set, not a list: one `upsert_items` can carry a whole imported
        // vocabulary, and a scan per item is the quadratic half of that.
        let known: HashSet<String> = self
            .sql
            .query(
                &format!(
                    "SELECT id FROM items WHERE id IN ({})",
                    placeholders(items.len())
                ),
                &ids,
            )?
            .iter()
            .map(|row| Ok(row.text("id")?.to_owned()))
            .collect::<Result<_>>()?;
        let facts = items
            .iter()
            .map(|item| {
                if known.contains(&item.id) {
                    Payload::ItemUpdated(ItemUpdated {
                        item_id: item.id.clone(),
                        fields: ItemFields {
                            term: Some(item.term.clone()),
                            meaning: Some(item.meaning.clone()),
                            romanization: item.romanization.clone(),
                            notes: item.notes.clone(),
                        },
                    })
                } else {
                    item_added_fact(item)
                }
            })
            .collect();
        self.commit_all(facts)
    }

    pub fn delete_item(&self, id: &str) -> Result<()> {
        self.commit(Payload::ItemDeleted(ItemDeleted {
            item_id: id.to_owned(),
        }))
    }

    /* ---- Cards --------------------------------------------------------- */

    /// Files one learner-graded review of a word card (`read`, `recall`,
    /// `listen`) and answers its event id, which an undo names. The duration
    /// is capped at a minute.
    pub fn review_card(&self, card: &str, grade: f64, duration_ms: f64) -> Result<ReviewFiled> {
        let Some(id) = CardId::parse(card) else {
            return Err(Error(format!("There is no card {card}.")));
        };
        if id.template.spec().graded_by != GradedBy::Learner {
            return Err(Error("That card is graded where it is practised.".into()));
        }
        let known = !self
            .sql
            .query(
                "SELECT 1 FROM items WHERE id = ? AND trim(term) <> '' AND trim(meaning) <> ''",
                &[Param::text(&id.subject)],
            )?
            .is_empty();
        if !known {
            return Err(Error("That word is gone.".into()));
        }
        let payload = CardReviewed {
            card: id.id(),
            grade,
            duration_ms: duration_ms.clamp(0.0, MAX_DURATION_MS),
            legacy: None,
            level: None,
            mistakes: None,
            hinted: None,
            item_id: None,
            word: None,
        };
        if !payload.is_valid() {
            return Err(Error("A grade is 1 to 4.".into()));
        }
        self.file_review(payload)
    }

    fn file_review(&self, payload: CardReviewed) -> Result<ReviewFiled> {
        let review_id = (self.ids)();
        self.commit_events(
            vec![(
                (self.clock)(),
                review_id.clone(),
                Payload::CardReviewed(payload),
            )],
            || Ok(()),
        )?;
        Ok(ReviewFiled { review_id })
    }

    /// Takes one review out of its card's fold.
    pub fn undo_card_review(&self, review_id: &str) -> Result<()> {
        self.commit(Payload::CardReviewUndone(CardReviewUndone {
            review_id: review_id.to_owned(),
        }))
    }

    /// Sets a card's status: `auto`, `active` or `suspended`.
    pub fn set_card_status(&self, card: &str, status: CardStatus) -> Result<()> {
        if CardId::parse(card).is_none() {
            return Err(Error(format!("There is no card {card}.")));
        }
        self.commit(Payload::CardStatusSet(CardStatusSet {
            card: card.to_owned(),
            status,
        }))
    }

    /// The review settings, every template and deck filled in.
    pub fn get_review_settings(&self) -> Result<ReviewSettings> {
        Ok(cards::settings(&*self.sql)?.filled())
    }

    pub fn set_review_settings(&self, settings: &ReviewSettings) -> Result<()> {
        if !settings.is_valid() {
            return Err(Error(
                "Retention is between 0 and 1, and days and limits are not negative.".into(),
            ));
        }
        self.commit(Payload::ReviewSettingsSet(settings.clone()))
    }

    /// The Words deck's queue now.
    pub fn review_queue(&self) -> Result<ReviewQueue> {
        let items = self.get_all_items()?;
        let view = WordView::load(&*self.sql, &*self.day, (self.clock)(), None)?;
        cards::words_queue(&*self.sql, &view, &items)
    }

    /// Both decks' counts.
    pub fn review_decks(&self) -> Result<Vec<DeckSummary>> {
        let words = self.review_queue()?;
        let (writing, owed) = writing::session(&*self.sql, &*self.day, (self.clock)(), None)?;
        Ok(vec![
            DeckSummary {
                deck: Deck::Words,
                due: words.due,
                owed: words.owed,
                new: words.new,
            },
            DeckSummary {
                deck: Deck::Writing,
                due: owed as f64,
                owed: owed as f64,
                new: (writing.len() - owed) as f64,
            },
        ])
    }

    /* ---- Challenge pool ---------------------------------------------- */

    /// Adds a freshly generated batch to the pool, `generatedAt` offset by index.
    pub fn add_to_pool(
        &self,
        challenges: &[Value],
        now: Option<f64>,
        topic: Option<&str>,
    ) -> Result<()> {
        if challenges.is_empty() {
            return Ok(());
        }
        let now = now.unwrap_or_else(|| (self.clock)());
        let trimmed = topic.map(str::trim).filter(|t| !t.is_empty());
        let facts = challenges
            .iter()
            .enumerate()
            .map(|(index, challenge)| {
                Payload::ChallengeAdded(ChallengeAdded {
                    challenge: Some(challenge.clone()),
                    generated_at: now + index as f64,
                    topic: trimmed.map(str::to_owned),
                })
            })
            .collect();
        self.commit_all(facts)
    }

    /// Every challenge the learner could still be shown — reported rows dropped.
    pub fn get_pool(&self) -> Result<Vec<Value>> {
        self.sql
            .query("SELECT * FROM challenges WHERE reported = 0", &[])?
            .iter()
            .map(challenge_row_from)
            .collect()
    }

    pub fn pool_size(&self) -> Result<f64> {
        let rows = self.sql.query(
            "SELECT count(*) AS count FROM challenges WHERE reported = 0",
            &[],
        )?;
        rows.first().map(|row| row.f64("count")).unwrap_or(Ok(0.0))
    }

    /// Stamps a challenge as served. A missing id is a no-op.
    pub fn record_serve(&self, id: &str, now: Option<f64>) -> Result<()> {
        let known = self
            .sql
            .query("SELECT 1 FROM challenges WHERE id = ?", &[Param::text(id)])?;
        if known.is_empty() {
            return Ok(());
        }
        self.commit(Payload::ChallengeServed(ChallengeServed {
            challenge_id: id.to_owned(),
            at: now.unwrap_or_else(|| (self.clock)()),
        }))
    }

    pub fn report_challenge(&self, id: &str) -> Result<()> {
        self.commit(Payload::ChallengeReported(ChallengeReported {
            challenge_id: id.to_owned(),
        }))
    }

    /// Looks challenges up by id, reported ones included. Ids that no longer exist are absent.
    pub fn get_challenges_by_ids(&self, ids: &[String]) -> Result<Vec<Value>> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let params: Vec<Param> = ids.iter().map(Param::text).collect();
        self.sql
            .query(
                &format!(
                    "SELECT content FROM challenges WHERE id IN ({})",
                    placeholders(ids.len())
                ),
                &params,
            )?
            .iter()
            .map(|row| parse_json(row.text("content")?))
            .collect()
    }

    /// The difficulty model's ratings as learned from every answer so far; a
    /// rating not listed is still at its start.
    pub fn get_ratings(&self) -> Result<Vec<StoredRating>> {
        crate::learned::read_ratings(&*self.sql)
    }

    /* ---- Results ----------------------------------------------------- */

    pub fn add_result(&self, result: &ChallengeResult) -> Result<()> {
        self.commit(Payload::ResultLogged(result.clone()))
    }

    /// Files one answered challenge, in one transaction: the result
    /// (`resultLogged`) and the pool's serve stamp (`challengeServed`) when the
    /// pool holds the challenge (a match round it never does). Practice reads
    /// card memory and never writes it.
    pub fn record_answer(&self, result: &ChallengeResult) -> Result<()> {
        let mut facts = vec![Payload::ResultLogged(result.clone())];
        let pooled = !self
            .sql
            .query(
                "SELECT 1 FROM challenges WHERE id = ?",
                &[Param::text(&result.challenge_id)],
            )?
            .is_empty();
        if pooled {
            facts.push(Payload::ChallengeServed(ChallengeServed {
                challenge_id: result.challenge_id.clone(),
                at: result.at,
            }));
        }
        self.commit_all(facts)
    }

    /// An escalation overturned an answer: it counts as `overturn.verdict`
    /// from now on, for the difficulty model.
    pub fn overturn_result(&self, overturn: &ResultOverturned) -> Result<()> {
        self.commit(Payload::ResultOverturned(overturn.clone()))
    }

    /// The most recent results, newest first.
    pub fn recent_results(&self, limit: i64) -> Result<Vec<ChallengeResult>> {
        if limit <= 0 {
            return Ok(Vec::new());
        }
        self.sql
            .query(
                "SELECT * FROM results ORDER BY at DESC LIMIT ?",
                &[Param::Integer(limit)],
            )?
            .iter()
            .map(result_from)
            .collect()
    }

    /// What the learner did on each local calendar day, oldest day first.
    ///
    /// Folded at read time from the four base tables rather than kept as an
    /// aggregate: a day is *any* day something happened — an answer, a card
    /// review, a lookup, a word added — and four counters maintained by
    /// four materializers would be four things to keep agreeing. The tables are
    /// small (a review a second for a year is still a few hundred thousand
    /// rows) and the day boundary is the host's, through `LocalDay`, which SQL
    /// cannot be asked to draw.
    pub fn get_daily_activity(&self) -> Result<Vec<DailyActivity>> {
        let mut days: BTreeMap<String, DailyActivity> = BTreeMap::new();
        let day_of = |at: f64, days: &mut BTreeMap<String, DailyActivity>| -> String {
            let day = self.day.local_day(at);
            days.entry(day.clone()).or_insert_with(|| DailyActivity {
                day: day.clone(),
                count: 0.0,
                correct: 0.0,
                almost: 0.0,
                wrong: 0.0,
                reviewed: 0.0,
                lookups: 0.0,
                added: 0.0,
            });
            day
        };

        for row in self
            .sql
            .query("SELECT at, verdict FROM results", &[])?
            .iter()
        {
            let day = day_of(row.f64("at")?, &mut days);
            let entry = days.get_mut(&day).expect("just inserted");
            entry.count += 1.0;
            match parse_enum::<Verdict>(row.text("verdict")?)? {
                Verdict::Correct => entry.correct += 1.0,
                Verdict::Almost => entry.almost += 1.0,
                Verdict::Wrong => entry.wrong += 1.0,
            }
        }

        // Every card review: a word's only while the word is still in the
        // garden — a forgotten word takes its history with it, and a review
        // for a word the log never added is present by arrival order, which a
        // read must not expose — and every character's.
        for row in self
            .sql
            .query(
                &format!(
                    "SELECT r.at AS at FROM cardReviews r
                     WHERE r.template NOT IN {WORD_TEMPLATES}
                        OR EXISTS (SELECT 1 FROM items i WHERE i.id = r.subject)"
                ),
                &[],
            )?
            .iter()
        {
            let day = day_of(row.f64("at")?, &mut days);
            days.get_mut(&day).expect("just inserted").reviewed += 1.0;
        }

        for row in self.sql.query("SELECT at FROM lookups", &[])?.iter() {
            let day = day_of(row.f64("at")?, &mut days);
            days.get_mut(&day).expect("just inserted").lookups += 1.0;
        }

        for row in self
            .sql
            .query(
                "SELECT introducedAt FROM items WHERE introducedAt IS NOT NULL",
                &[],
            )?
            .iter()
        {
            let day = day_of(row.f64("introducedAt")?, &mut days);
            days.get_mut(&day).expect("just inserted").added += 1.0;
        }

        Ok(days.into_values().collect())
    }

    /// The deck at the end of each local day, from the first card review to
    /// today, oldest first: how many cards were due, how many had been
    /// reviewed at all, and how many were mature. A day no count moved on is
    /// absent.
    ///
    /// Replayed at read time from every card's reviews (`cards::card_histories`):
    /// after a review the card is due from its `due` until the next review, or
    /// until now after the last; it is in the deck from its first review, and
    /// mature while the stability its latest review left is at least
    /// [`sapling_srs::MATURE_STABILITY_DAYS`]. A sweep over those intervals
    /// gives the counts.
    pub fn deck_history(&self) -> Result<Vec<DeckDay>> {
        let now = (self.clock)();
        let histories = cards::card_histories(&*self.sql)?;
        let mut first: Option<f64> = None;
        // (at, due, cards, mature) deltas.
        let mut events: Vec<(f64, [f64; 3])> = Vec::new();
        for steps in &histories {
            let mut was_mature = false;
            for (k, step) in steps.iter().enumerate() {
                if step.at <= now {
                    let mature = step.stability >= sapling_srs::MATURE_STABILITY_DAYS;
                    let entered = if k == 0 { 1.0 } else { 0.0 };
                    let matured = f64::from(u8::from(mature)) - f64::from(u8::from(was_mature));
                    if entered != 0.0 || matured != 0.0 {
                        events.push((step.at, [0.0, entered, matured]));
                    }
                    was_mature = mature;
                }
                let end = steps.get(k + 1).map(|next| next.at);
                if step.due >= end.unwrap_or(now) || step.due > now {
                    continue;
                }
                events.push((step.due, [1.0, 0.0, 0.0]));
                if let Some(end) = end.filter(|&end| end <= now) {
                    events.push((end, [-1.0, 0.0, 0.0]));
                }
            }
            if let Some(step) = steps.first() {
                first = Some(first.map_or(step.at, |f: f64| f.min(step.at)));
            }
        }
        let Some(first) = first else {
            return Ok(vec![]);
        };
        events.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut days: BTreeMap<String, [f64; 3]> = BTreeMap::new();
        let mut counts = [0.0; 3];
        for (at, delta) in events {
            for (count, d) in counts.iter_mut().zip(delta) {
                *count += d;
            }
            days.insert(self.day.local_day(at), counts);
        }
        days.entry(self.day.local_day(first)).or_insert([0.0; 3]);
        days.insert(self.day.local_day(now), counts);
        Ok(days
            .into_iter()
            .map(|(day, [due, cards, mature])| DeckDay {
                day,
                due,
                cards,
                mature,
            })
            .collect())
    }

    /// Records one closed span of active study on a text: it began at `at`
    /// and was active for `ms`. The envelope carries `at` — when the learner
    /// did the thing — not the moment the span was written, which is its end.
    pub fn record_study(&self, text_id: &str, at: f64, ms: f64) -> Result<()> {
        self.commit_all_at(
            at,
            vec![Payload::Studied(Studied {
                text_id: Some(text_id.to_owned()),
                source: StudySource::Text,
                ms,
            })],
        )
    }

    /// [`Core::record_study`] for a span in the textbook page viewer, which
    /// names no document.
    pub fn record_textbook_study(&self, at: f64, ms: f64) -> Result<()> {
        self.commit_all_at(
            at,
            vec![Payload::Studied(Studied {
                text_id: None,
                source: StudySource::Textbook,
                ms,
            })],
        )
    }

    /// Study time per mode and whole local hour, every hour starting at or
    /// after `since`, oldest first.
    ///
    /// Folded at read time from the base tables, as `get_daily_activity` is,
    /// and for the same reason: the hour is the host's (`LocalDay`), and the
    /// tables are small. **Input** is the `studied` spans on texts, each split
    /// across the hours its wall-clock interval crosses, and **textbook** the
    /// page viewer's spans, split the same way. **Output** is conversation
    /// turns: a run of turns no more than five minutes apart counts from the
    /// first to the last plus a minute, split the same way. **Practice** is
    /// answers counted into the hour they were given, and **words** the words
    /// added (`items.introducedAt`, as `get_daily_activity`'s `added`), and
    /// **writing** the characters written (every `write` card review, hinted
    /// or not), all three with no minutes. **Review** counts the hour's
    /// word-card reviews and sums their durations (`reviewTime`, kept when the
    /// word is deleted, as `studied` spans are). Any other hour whose minutes
    /// round to nothing is left out.
    pub fn study_sessions(&self, since: f64) -> Result<Vec<StudySession>> {
        let mut buckets: BTreeMap<(StudyMode, i64), Bucket> = BTreeMap::new();

        for row in self
            .sql
            .query("SELECT at, ms, source FROM studied", &[])?
            .iter()
        {
            let at = row.f64("at")?;
            let mode = if row.text("source")? == StudySource::Textbook.as_str() {
                StudyMode::Textbook
            } else {
                StudyMode::Input
            };
            self.spread(&mut buckets, mode, at, at + row.f64("ms")?);
        }

        let turns: Vec<f64> = self
            .sql
            .query("SELECT at FROM conversationTurns ORDER BY at", &[])?
            .iter()
            .map(|row| row.f64("at"))
            .collect::<Result<_>>()?;
        let mut runs: Vec<(f64, f64)> = Vec::new();
        for at in turns {
            match runs.last_mut() {
                Some((_, last)) if at - *last <= OUTPUT_GAP_MS => *last = at,
                _ => runs.push((at, at)),
            }
        }
        for (first, last) in runs {
            self.spread(
                &mut buckets,
                StudyMode::Output,
                first,
                last + OUTPUT_TAIL_MS,
            );
        }

        for row in self.sql.query("SELECT at FROM results", &[])?.iter() {
            let at = row.f64("at")?;
            let hour = self.day.local_hour(at) as i64;
            let bucket = buckets.entry((StudyMode::Practice, hour)).or_default();
            bucket.touch(at);
            bucket.count += 1.0;
        }

        for row in self
            .sql
            .query(
                "SELECT introducedAt FROM items WHERE introducedAt IS NOT NULL",
                &[],
            )?
            .iter()
        {
            let at = row.f64("introducedAt")?;
            let hour = self.day.local_hour(at) as i64;
            let bucket = buckets.entry((StudyMode::Words, hour)).or_default();
            bucket.touch(at);
            bucket.count += 1.0;
        }

        for row in self
            .sql
            .query("SELECT at FROM cardReviews WHERE template = 'write'", &[])?
            .iter()
        {
            let at = row.f64("at")?;
            let hour = self.day.local_hour(at) as i64;
            let bucket = buckets.entry((StudyMode::Writing, hour)).or_default();
            bucket.touch(at);
            bucket.count += 1.0;
        }

        for row in self
            .sql
            .query("SELECT at, durationMs FROM reviewTime", &[])?
            .iter()
        {
            let at = row.f64("at")?;
            let hour = self.day.local_hour(at) as i64;
            let bucket = buckets.entry((StudyMode::Review, hour)).or_default();
            bucket.touch(at);
            bucket.ms += row.f64("durationMs")?;
            bucket.count += 1.0;
        }

        let mut sessions: Vec<StudySession> = buckets
            .into_iter()
            .filter(|((_, hour), _)| *hour as f64 >= since)
            .filter_map(|((mode, hour), bucket)| {
                let minutes = minutes_of(bucket.ms);
                let counted = matches!(
                    mode,
                    StudyMode::Practice | StudyMode::Words | StudyMode::Writing | StudyMode::Review
                );
                if !counted && minutes <= 0.0 {
                    return None;
                }
                let count = |of: StudyMode| if mode == of { bucket.count } else { 0.0 };
                Some(StudySession {
                    id: format!("{}-{hour}", mode.as_str()),
                    at: bucket.at?,
                    mode,
                    minutes,
                    answers: count(StudyMode::Practice),
                    words: count(StudyMode::Words),
                    characters: count(StudyMode::Writing),
                    reviews: count(StudyMode::Review),
                })
            })
            .collect();
        sessions.sort_by(|a, b| a.at.total_cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
        Ok(sessions)
    }

    /// Credits `[start, end]` to `mode`, cut at every local hour it crosses.
    fn spread(
        &self,
        buckets: &mut BTreeMap<(StudyMode, i64), Bucket>,
        mode: StudyMode,
        start: f64,
        end: f64,
    ) {
        let mut at = start;
        while at < end {
            let hour = self.day.local_hour(at);
            // The next hour is wherever the calendar says it starts; a zone
            // change can move that, but never backwards past this one.
            let next = self.day.local_hour(hour + HOUR_MS);
            let next = if next > at { next } else { hour + HOUR_MS };
            let until = end.min(next);
            let bucket = buckets.entry((mode, hour as i64)).or_default();
            bucket.touch(at);
            bucket.ms += until - at;
            at = until;
        }
    }

    /* ---- Reading texts, word marks and lookups ----------------------- */

    /// Stores one new text: its body as an object and a `textAdded` that names
    /// it, in one transaction, so the event never exists without the bytes it
    /// points at. A body over [`MAX_OBJECT_BYTES`] is refused — no relay could
    /// hold it, and a text that could never sync is worse than one not kept.
    pub fn add_text(&self, text: &ReadingText) -> Result<()> {
        if !valid_media(&text.media) {
            return Err(Error(TWO_OF_A_KIND.into()));
        }
        let object = TextContent {
            segments: text.segments.clone(),
        }
        .to_object();
        if object.bytes.len() > MAX_OBJECT_BYTES {
            return Err(Error(
                "This text is too long to keep: its body is over 1 MiB.".into(),
            ));
        }
        let mut facts = vec![Payload::TextAdded(TextAdded::by_reference(
            text,
            object.hash.clone(),
        ))];
        // A `textAdded` names one recording; a second rides in a set beside it.
        if text.media.len() > 1 {
            facts.push(Payload::TextMediaSet(TextMediaSet {
                text_id: text.id.clone(),
                media: text.media.clone(),
            }));
        }
        self.commit_with((self.clock)(), facts, || {
            self.store_object(&object).map(|_| ())
        })
    }

    /// Replaces a text's recordings — the whole list, empty for none.
    pub fn set_text_media(&self, id: &str, media: &[ReadingMedia]) -> Result<()> {
        if !valid_media(media) {
            return Err(Error(TWO_OF_A_KIND.into()));
        }
        self.commit(Payload::TextMediaSet(TextMediaSet {
            text_id: id.to_owned(),
            media: media.to_vec(),
        }))
    }

    /// Every text whose body this device can show, newest first. A text whose
    /// current object has not arrived is left out until it does.
    pub fn get_texts(&self) -> Result<Vec<ReadingText>> {
        self.readable_texts("ORDER BY createdAt DESC", &[])
    }

    /// One text, or `None` when it is deleted, unknown, or its body absent.
    pub fn get_text(&self, id: &str) -> Result<Option<ReadingText>> {
        Ok(self
            .readable_texts("WHERE id = ?", &[Param::text(id)])?
            .into_iter()
            .next())
    }

    /// [`READABLE_TEXTS`] under `tail`. A body that will not parse as segments
    /// — an object that is JSON but not a text — is skipped like an absent one,
    /// so one bad object cannot fail the whole library.
    fn readable_texts(&self, tail: &str, params: &[Param]) -> Result<Vec<ReadingText>> {
        Ok(self
            .sql
            .query(&format!("SELECT * FROM {READABLE_TEXTS} {tail}"), params)?
            .iter()
            .filter_map(|row| text_from(row).ok())
            .collect())
    }

    /* ---- Content objects ---------------------------------------------- */

    /// Keeps one object if its name verifies and its bytes are JSON. Answers
    /// whether it was accepted (already held counts). Not a fact: no event,
    /// nothing materialised — a text that names it is simply readable now.
    fn store_object(&self, object: &ContentObject) -> Result<bool> {
        if !acceptable(object) {
            return Ok(false);
        }
        self.sql.exec(
            "INSERT OR IGNORE INTO objects (hash, bytes) VALUES (?, ?)",
            &[Param::text(&object.hash), Param::text(&object.bytes)],
        )?;
        Ok(true)
    }

    /// Stores objects that arrived from outside — a sync fetch, a fixture —
    /// each verified against its name; a mismatch is refused, never kept. One
    /// transaction; answers how many were accepted.
    pub fn put_objects(&self, objects: &[ContentObject]) -> Result<usize> {
        self.transaction(|| {
            let mut accepted = 0;
            for object in objects {
                if self.store_object(object)? {
                    accepted += 1;
                }
            }
            Ok(accepted)
        })
    }

    /// The objects among `hashes` this device holds, in `hashes` order.
    pub fn get_objects(&self, hashes: &[String]) -> Result<Vec<ContentObject>> {
        let mut found = Vec::new();
        for hash in hashes {
            if let Some(row) = self
                .sql
                .query(
                    "SELECT hash, bytes FROM objects WHERE hash = ?",
                    &[Param::text(hash)],
                )?
                .first()
            {
                found.push(ContentObject {
                    hash: row.text("hash")?.to_owned(),
                    bytes: row.text("bytes")?.to_owned(),
                });
            }
        }
        Ok(found)
    }

    /// Every object a text's current body names that this device lacks.
    pub fn missing_objects(&self) -> Result<Vec<String>> {
        self.sql
            .query(MISSING_OBJECTS, &[])?
            .iter()
            .map(|row| Ok(row.text("hash")?.to_owned()))
            .collect()
    }

    /// The best timed cues of YouTube texts to hear one of `terms` in, best
    /// first, at most [`clips::TIER_CAP`]; empty when none holds one. SQL
    /// narrows by substring, newest text first and in cue order — no length
    /// order, which is the bias the ranking replaced — and `clips.rs` ranks
    /// the candidates against `sentence` (the challenge's target-language text
    /// as served) and the learner's own words, because SQLite has no notion of
    /// a word.
    pub fn clips_for(&self, terms: &[String], sentence: Option<&str>) -> Result<Vec<Clip>> {
        let terms = lowered(terms);
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let candidates = self
            .cues_containing(&terms, true, Some(CLIP_CANDIDATES))?
            .iter()
            .map(|row| {
                Ok(Clip {
                    text_id: row.text("textId")?.to_owned(),
                    title: row.text("title")?.to_owned(),
                    video_id: row.text("videoId")?.to_owned(),
                    start: row.f64("start")?,
                    end: row.f64("end")?,
                    text: row.text("text")?.to_owned(),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        if candidates.is_empty() {
            return Ok(Vec::new());
        }
        let known = self.known_terms()?;
        Ok(clips::best_tier(candidates, &terms, sentence, &known))
    }

    /// For each of these words, the timed cues of any imported text (YouTube
    /// or a file, or none) that hold its term as a word, newest text first
    /// and in cue order, at most [`CUES_PER_WORD`] each: what a local
    /// cue-based challenge is built from. The whole-word rule is `clips_for`'s.
    pub fn cues_for(&self, item_ids: &[String]) -> Result<Vec<CueCandidate>> {
        let known = self.known_terms()?;
        let mut words: Vec<(String, String)> = Vec::new();
        for row in self
            .sql
            .query("SELECT id, term FROM items WHERE term IS NOT NULL", &[])?
        {
            let id = row.text("id")?;
            let term = row.text("term")?.trim().to_lowercase();
            if !term.is_empty() && item_ids.iter().any(|wanted| wanted == id) {
                words.push((id.to_owned(), term));
            }
        }
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let terms: Vec<String> = words.iter().map(|(_, term)| term.clone()).collect();
        let rows = self.cues_containing(&lowered(&terms), false, None)?;
        let mut out = Vec::new();
        for (id, term) in &words {
            let longer: Vec<&str> = known
                .iter()
                .map(String::as_str)
                .filter(|k| k.len() > term.len() && k.contains(term.as_str()))
                .collect();
            let mut found = 0;
            for row in &rows {
                if found == CUES_PER_WORD {
                    break;
                }
                let text = row.text("text")?;
                if !text.to_lowercase().contains(term.as_str())
                    || find_word(text, term, &longer).is_none()
                {
                    continue;
                }
                found += 1;
                out.push(CueCandidate {
                    item_id: id.clone(),
                    text_id: row.text("textId")?.to_owned(),
                    video_id: row.opt_text("videoId")?.map(str::to_owned),
                    start: row.f64("start")?,
                    end: row.f64("end")?,
                    text: text.to_owned(),
                });
            }
        }
        Ok(out)
    }

    /// Timed cues holding one of `terms` (lowercase) as a substring, newest
    /// text first and in cue order. `videoId` is set for YouTube media only.
    fn cues_containing(
        &self,
        terms: &[String],
        youtube_only: bool,
        limit: Option<i64>,
    ) -> Result<Vec<Row>> {
        let matches = vec!["instr(lower(json_extract(s.value, '$.text')), ?) > 0"; terms.len()];
        let sql = format!(
            "SELECT t.id AS textId, t.title AS title, {YOUTUBE_ID} AS videoId,
                    json_extract(s.value, '$.start') AS start,
                    json_extract(s.value, '$.end') AS end,
                    json_extract(s.value, '$.text') AS text
             FROM {READABLE_TEXTS} t, json_each(t.segments) s
             WHERE {}json_extract(s.value, '$.start') IS NOT NULL
               AND json_extract(s.value, '$.end') IS NOT NULL
               AND ({})
             ORDER BY t.createdAt DESC, t.id, s.key{}",
            if youtube_only {
                format!("{YOUTUBE_ID} IS NOT NULL AND ")
            } else {
                String::new()
            },
            matches.join(" OR "),
            limit.map_or(String::new(), |n| format!(" LIMIT {n}"))
        );
        let params: Vec<Param> = terms.iter().map(Param::text).collect();
        self.sql.query(&sql, &params)
    }

    /// Every term the learner has: what a whole word is in a script without
    /// spaces, since a term covered by a longer known word is that word.
    fn known_terms(&self) -> Result<Vec<String>> {
        self.sql
            .query("SELECT term FROM items WHERE term IS NOT NULL", &[])?
            .iter()
            .map(|row| Ok(row.text("term")?.trim().to_lowercase()))
            .collect()
    }

    pub fn delete_text(&self, id: &str) -> Result<()> {
        self.commit(Payload::TextDeleted(TextDeleted {
            text_id: id.to_owned(),
        }))
    }

    /// Marks a word known, or takes the mark back. Terms are stored trimmed.
    pub fn mark_word(&self, term: &str, known: bool) -> Result<()> {
        let trimmed = term.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        self.commit(Payload::WordMarked(WordMarked {
            term: trimmed.to_owned(),
            known,
        }))
    }

    pub fn get_known_terms(&self) -> Result<Vec<String>> {
        self.sql
            .query("SELECT term FROM wordMarks WHERE known = 1", &[])?
            .iter()
            .map(|row| Ok(row.text("term")?.to_owned()))
            .collect()
    }

    /// Records that the learner opened a word's card. Write-only for now.
    pub fn record_lookup(&self, term: &str, text_id: &str, item_id: Option<&str>) -> Result<()> {
        let trimmed = term.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        self.commit(Payload::WordLookedUp(WordLookedUp {
            term: trimmed.to_owned(),
            item_id: item_id.map(str::to_owned),
            text_id: text_id.to_owned(),
        }))
    }

    /* ---- Character writing ------------------------------------------- */

    /// Files one written character as a `write` card review, its grade
    /// computed from the facts. Refuses anything but one Han character on the
    /// ladder.
    pub fn record_writing(&self, practice: &WritingPractice) -> Result<ReviewFiled> {
        let written = Written {
            level: practice.level,
            mistakes: practice.mistakes,
            hinted: practice.hinted,
        };
        let payload = CardReviewed {
            card: CardId::new(Template::Write, &practice.character).id(),
            grade: f64::from(write::grade_of(written) as u8),
            duration_ms: practice.duration_ms.clamp(0.0, MAX_DURATION_MS),
            legacy: None,
            level: Some(practice.level),
            mistakes: Some(practice.mistakes),
            hinted: Some(practice.hinted),
            item_id: Some(practice.item_id.clone()),
            word: Some(practice.word.clone()),
        };
        if !payload.is_valid() {
            return Err(Error(
                "A practice names one Han character at a level from 0 to 3.".into(),
            ));
        }
        self.file_review(payload)
    }

    pub fn get_characters(&self) -> Result<Vec<WritingCharacter>> {
        writing::characters(&*self.sql, (self.clock)())
    }

    pub fn writing_session(&self, new_limit: Option<usize>) -> Result<Vec<WritingCard>> {
        let limit = new_limit.unwrap_or(writing::NEW_PER_SESSION);
        Ok(writing::session(&*self.sql, &*self.day, (self.clock)(), Some(limit))?.0)
    }

    /* ---- Conversations ----------------------------------------------- */

    pub fn add_conversation(&self, conversation: &Conversation) -> Result<()> {
        self.commit(Payload::ConversationStarted(conversation.clone()))
    }

    pub fn add_exchange(&self, exchange: &ConversationExchange) -> Result<()> {
        self.commit(Payload::TurnAdded(exchange.clone()))
    }

    /// Every conversation, newest first, each with its turn count, last activity and outcome.
    pub fn get_conversations(&self) -> Result<Vec<ConversationSummary>> {
        self.sql
            .query(
                "SELECT c.id, c.scenario, c.topic, c.createdAt,
				        count(t.idx) AS turnCount, max(t.at) AS lastTurnAt,
				        (SELECT json_extract(t2.teacher, '$.outcome')
				         FROM conversationTurns t2
				         WHERE t2.conversationId = c.id
				           AND json_extract(t2.teacher, '$.outcome') IS NOT NULL
				         ORDER BY t2.idx DESC LIMIT 1) AS outcome
				 FROM conversations c
				 LEFT JOIN conversationTurns t ON t.conversationId = c.id
				 GROUP BY c.id
				 ORDER BY c.createdAt DESC",
                &[],
            )?
            .iter()
            .map(|row| {
                let outcome = match row.opt_text("outcome")? {
                    Some("achieved") => Some(ConversationOutcome::Achieved),
                    Some("failed") => Some(ConversationOutcome::Failed),
                    _ => None,
                };
                Ok(ConversationSummary {
                    conversation: conversation_from(row)?,
                    turn_count: row.f64("turnCount")?,
                    last_turn_at: row.opt_f64("lastTurnAt")?,
                    outcome,
                })
            })
            .collect()
    }

    /// One conversation and its whole transcript in `idx` order.
    pub fn get_conversation(&self, id: &str) -> Result<Option<ConversationDetail>> {
        let rows = self.sql.query(
            "SELECT * FROM conversations WHERE id = ?",
            &[Param::text(id)],
        )?;
        let Some(row) = rows.first() else {
            return Ok(None);
        };
        // Read by id rather than joined, so a turn that outran its
        // `conversationStarted` across a sync is still picked up once the scene lands.
        let turns = self.sql.query(
            "SELECT idx, learner, teacher FROM conversationTurns WHERE conversationId = ? ORDER BY idx",
            &[Param::text(id)],
        )?;
        let exchanges = turns
            .iter()
            .map(|turn| {
                Ok(ConversationExchange {
                    conversation_id: id.to_owned(),
                    index: turn.f64("idx")?,
                    learner: match turn.opt_text("learner")? {
                        Some(learner) => Some(parse_json::<ConversationLearnerTurn>(learner)?),
                        None => None,
                    },
                    teacher: parse_json::<ConversationTeacherTurn>(turn.text("teacher")?)?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Some(ConversationDetail {
            conversation: conversation_from(row)?,
            exchanges,
        }))
    }

    pub fn delete_conversation(&self, id: &str) -> Result<()> {
        self.commit(Payload::ConversationDeleted(ConversationDeleted {
            conversation_id: id.to_owned(),
        }))
    }

    /* ---- Export / import --------------------------------------------- */

    /// Empties the whole database, log included.
    pub fn reset_data(&self) -> Result<()> {
        self.transaction(|| {
            for table in DERIVED_TABLES
                .iter()
                .chain(["events", "meta", "objects"].iter())
            {
                self.sql.exec(&format!("DELETE FROM {table}"), &[])?;
            }
            Ok(())
        })
    }

    /// Log rows as the log holds them — every row the query returned, in its
    /// order, payloads uninterpreted.
    ///
    /// Push and export both read through here, and neither may ask whether this
    /// build understands a row: one it cannot type still has to reach the
    /// server and still has to appear in a backup file, or a device that never
    /// learned an event kind quietly becomes where those events go to die.
    fn log_events(&self, sql: &str, params: &[Param]) -> Result<Vec<RawEvent>> {
        self.sql
            .query(sql, params)?
            .iter()
            .map(raw_from_row)
            .collect()
    }

    /// The whole log as JSON, in log order — `JSON.stringify(envelope, null, 2)`
    /// — with every object its events reference, across every profile.
    ///
    /// The references are [`object_refs`]' — the same function push derives
    /// the relay's edges with — so a `profileEvent`-wrapped text in another
    /// library carries its body too, and an inline text references nothing.
    /// One this device lacks is left out rather than failing the export: it is
    /// a state, not an error, and sync fetches it later.
    pub fn export_data(&self) -> Result<String> {
        let events = self.log_events(
            &format!("SELECT id, type, at, device, payload FROM events ORDER BY {LOG_ORDER}"),
            &[],
        )?;
        let hashes: Vec<String> = events
            .iter()
            .flat_map(|event| object_refs(event).objects)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let objects = self
            .get_objects(&hashes)?
            .into_iter()
            .map(|object| (object.hash, object.bytes))
            .collect();
        let envelope = ExportEnvelope {
            version: EXPORT_VERSION,
            exported_at: (self.clock)(),
            events,
            objects,
        };
        Ok(serde_json::to_string_pretty(&envelope)?)
    }

    /// Restores a dump: a v3 or v4 file is unioned into the log and the read
    /// model rebuilt; a v1/v2 file replaces the item list wholesale.
    ///
    /// A v4 file's objects are checked before anything is written — each by
    /// the same test `put_objects` applies — and one that fails refuses the
    /// whole file: a backup that lies about a body is not one to half-trust.
    /// Otherwise they are stored in the same transaction as the events, so
    /// every text the file names is readable the moment the import returns.
    pub fn import_data(&self, json: &str) -> Result<()> {
        let parsed: Value = serde_json::from_str(json)
            .map_err(|_| Error("Import failed: the file is not valid JSON.".into()))?;
        let Some(object) = parsed.as_object() else {
            return Err(Error("Import failed: unexpected file contents.".into()));
        };
        let version = object.get("version").and_then(Value::as_f64);

        if let Some(version) = version.filter(|v| LOG_IMPORT_VERSIONS.contains(v)) {
            let Some(raw_events) = object.get("events").and_then(Value::as_array) else {
                return Err(Error("Import failed: missing event list.".into()));
            };
            let objects = if version >= 4.0 {
                exported_objects(object.get("objects"))?
            } else {
                Vec::new()
            };
            let events: Vec<RawEvent> = raw_events.iter().filter_map(parse_envelope).collect();
            return self.transaction(|| {
                for object in &objects {
                    self.store_object(object)?;
                }
                let m = self.materializer();
                for event in &events {
                    m.insert_only(event)?;
                }
                m.rebuild()
            });
        }

        match version {
            Some(v) if LEGACY_IMPORT_VERSIONS.contains(&v) => self.import_legacy(object),
            _ => Err(Error(format!(
                "Import failed: unsupported export version {}.",
                object
                    .get("version")
                    .map(Value::to_string)
                    .unwrap_or_else(|| "undefined".into())
            ))),
        }
    }

    /// v1/v2: replaces the item list wholesale, as those envelopes meant.
    fn import_legacy(&self, parsed: &Map<String, Value>) -> Result<()> {
        let Some(items) = parsed.get("items").and_then(Value::as_array) else {
            return Err(Error("Import failed: missing item list.".into()));
        };
        let profile = match parsed.get("profile") {
            None | Some(Value::Null) => None,
            Some(Value::Object(_)) => Some(serde_json::from_value::<Profile>(
                parsed["profile"].clone(),
            )?),
            Some(_) => return Err(Error("Import failed: malformed profile.".into())),
        };
        let items: Vec<LegacyItem> = items
            .iter()
            .map(|item| Ok(serde_json::from_value(item.clone())?))
            .collect::<Result<_>>()?;

        let now = (self.clock)();
        let mut events = Vec::new();
        for row in self.sql.query("SELECT id FROM items", &[])? {
            events.push((
                now,
                (self.ids)(),
                Payload::ItemDeleted(ItemDeleted {
                    item_id: row.text("id")?.to_owned(),
                }),
            ));
        }
        // An old file's history arrives as legacy `read` reviews, each at the
        // moment it was given.
        for LegacyItem { item, history } in &items {
            events.push((now, (self.ids)(), item_added_fact(item)));
            for entry in history {
                events.push((
                    entry.at,
                    (self.ids)(),
                    Payload::CardReviewed(CardReviewed {
                        card: CardId::new(Template::Read, &item.id).id(),
                        grade: entry.grade,
                        duration_ms: 0.0,
                        legacy: Some(true),
                        level: None,
                        mistakes: None,
                        hinted: None,
                        item_id: None,
                        word: None,
                    }),
                ));
            }
        }

        self.commit_events(events, || Ok(()))?;
        match profile {
            Some(profile) => self.save_profile(&profile),
            None => Ok(()),
        }
    }

    /* ---- Sync -------------------------------------------------------- */

    /// Up to `limit` events the server has not acknowledged, in log order.
    ///
    /// Exactly the first `limit` unpushed rows, with no gaps: a row this build
    /// cannot type is pushed like any other, so nothing behind it starves
    /// behind a page that never empties.
    pub fn pending_events(&self, limit: i64) -> Result<Vec<RawEvent>> {
        self.log_events(
            &format!(
                "SELECT id, type, at, device, payload FROM events
					 WHERE seq IS NULL ORDER BY {LOG_ORDER} LIMIT ?"
            ),
            &[Param::Integer(limit)],
        )
    }

    /// Stamps the `seq` the server assigned each id. Returns how many were stamped.
    pub fn mark_pushed(&self, seqs: &[(String, f64)]) -> Result<usize> {
        self.transaction(|| {
            for (id, seq) in seqs {
                self.sql.exec(
                    "UPDATE events SET seq = ? WHERE id = ?",
                    &[Param::number(*seq), Param::text(id)],
                )?;
            }
            Ok(seqs.len())
        })
    }

    /// Applies a page pulled from the server, in arrival order. Rows are raw:
    /// one that is not an envelope at all, or carries no `seq`, is skipped.
    /// Returns how many reached the log.
    ///
    /// A payload this build cannot read costs its merge rule and nothing else —
    /// the row lands in the log, is pushed on and exported like the rest, and a
    /// build that knows the kind materialises it on its next rebuild.
    pub fn apply_remote(&self, events: &[Value]) -> Result<usize> {
        self.transaction(|| {
            let m = self.materializer();
            let mut applied = 0;
            for raw in events {
                let (Some(seq), Some(event)) = (seq_of(raw), parse_envelope(raw)) else {
                    continue;
                };
                m.ingest_raw(&event, Some(seq))?;
                applied += 1;
            }
            m.settle()?;
            Ok(applied)
        })
    }

    /// The pull cursor: the highest `seq` whose page has been applied, `0` before the first.
    pub fn get_pull_cursor(&self) -> Result<f64> {
        let rows = self.sql.query(
            "SELECT value FROM meta WHERE key = ?",
            &[Param::text(PULL_CURSOR_KEY)],
        )?;
        Ok(rows
            .first()
            .and_then(|row| row.opt_text("value").ok().flatten())
            .and_then(parse_int)
            .unwrap_or(0.0))
    }

    pub fn set_pull_cursor(&self, cursor: f64) -> Result<()> {
        self.sql.exec(
            "INSERT INTO meta (key, value) VALUES (?, ?)
				 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            &[
                Param::text(PULL_CURSOR_KEY),
                Param::text(cursor.to_string()),
            ],
        )
    }

    /// Makes `room` the relay room the push stamps and the pull cursor
    /// describe, clearing both first when they described another — or when no
    /// room is recorded, which is every device that synced before rooms were:
    /// it may already have been re-pointed once and carry another room's
    /// position, and a whole resend is harmless where a skipped event is not.
    /// One transaction; answers whether anything was cleared.
    ///
    /// Clearing the stamps only moves pushed rows back into the `seq IS NULL`
    /// group of `LOG_ORDER`, in `rowid` order — the order this device applied
    /// them in — so the read tables are untouched and nothing is rebuilt.
    pub fn follow_sync_room(&self, room: &str) -> Result<bool> {
        self.transaction(|| {
            let rows = self.sql.query(
                "SELECT value FROM meta WHERE key = ?",
                &[Param::text(SYNC_ROOM_KEY)],
            )?;
            let held = rows
                .first()
                .map(|row| row.opt_text("value"))
                .transpose()?
                .flatten();
            if held == Some(room) {
                return Ok(false);
            }
            self.sql
                .exec("UPDATE events SET seq = NULL WHERE seq IS NOT NULL", &[])?;
            self.sql.exec(
                "DELETE FROM meta WHERE key = ?",
                &[Param::text(PULL_CURSOR_KEY)],
            )?;
            self.sql.exec(
                "INSERT INTO meta (key, value) VALUES (?, ?)
				 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                &[Param::text(SYNC_ROOM_KEY), Param::text(room)],
            )?;
            Ok(true)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sapling_domain::types::{ItemKind, Level, TextSource, Verdict};

    #[test]
    fn parse_enum_takes_the_stored_name_and_refuses_anything_else() {
        assert_eq!(parse_enum::<ItemKind>("vocab").unwrap(), ItemKind::Vocab);
        assert_eq!(parse_enum::<Verdict>("almost").unwrap(), Verdict::Almost);
        assert_eq!(parse_enum::<Level>("advanced").unwrap(), Level::Advanced);
        assert_eq!(
            parse_enum::<TextSource>("imported").unwrap(),
            TextSource::Imported
        );
        assert!(parse_enum::<ItemKind>("Vocab").is_err());
        assert!(parse_enum::<Verdict>("").is_err());
        assert!(parse_enum::<Level>("\"beginner\"").is_err());
    }

    #[test]
    fn parse_int_reads_a_leading_integer_like_javascript() {
        assert_eq!(parse_int("42"), Some(42.0));
        assert_eq!(parse_int("12abc"), Some(12.0));
        assert_eq!(parse_int("-7"), Some(-7.0));
        assert_eq!(parse_int("abc"), None);
        assert_eq!(parse_int(""), None);
    }

    #[test]
    fn seq_of_wants_a_positive_integer() {
        assert_eq!(seq_of(&serde_json::json!({ "seq": 3 })), Some(3.0));
        assert_eq!(seq_of(&serde_json::json!({ "seq": 0 })), None);
        assert_eq!(seq_of(&serde_json::json!({ "seq": 1.5 })), None);
        assert_eq!(seq_of(&serde_json::json!({ "seq": "3" })), None);
        assert_eq!(seq_of(&serde_json::json!({})), None);
    }
}
