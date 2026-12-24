//! The event model: immutable facts, and the only thing sync moves. Merge rules
//! are `sapling-db`'s.
//!
//! A payload struct must name every optional field its type carries, or serde
//! drops it on the device the event arrives at.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use crate::cards::write::Written;
use crate::cards::{CardId, CardStatus, ReviewSettings, Template};
use crate::objects::is_object_hash;
use crate::types::{
    absent_or, valid_media, ChallengeResult, Conversation, ConversationExchange, ItemKind, Profile,
    ReadingMedia, ReadingText, Segment, StudySource, TextSource, Verdict,
};
use crate::writing::{single_han, WRITING_LEVELS};

/// Hands each event type to `visit` with its payload type.
pub trait PayloadVisitor {
    fn visit<T: TS + 'static>(&mut self, kind: EventType);
}

/// Declares every event: its wire name, its payload and, after `=>`, what a
/// payload that parses must also satisfy.
macro_rules! events {
    ($($event:ident $name:literal $payload:ty $(=> $valid:expr)?;)+) => {
        /// Every kind of fact the log holds.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
        #[serde(rename_all = "camelCase")]
        pub enum EventType {
            $($event),+
        }

        names!(EventType { $($event => $name),+ });

        /// One parsed payload; the variant is the event type.
        #[derive(Debug, Clone, PartialEq, Serialize)]
        #[serde(untagged)]
        pub enum Payload {
            $($event($payload)),+
        }

        impl Payload {
            pub fn kind(&self) -> EventType {
                match self {
                    $(Payload::$event(_) => EventType::$event),+
                }
            }
        }

        /// Parses one payload as the shape its type names.
        pub fn parse_payload(kind: EventType, raw: &Value) -> Option<Payload> {
            match kind {
                $(EventType::$event => {
                    let payload: $payload = serde_json::from_value(raw.clone()).ok()?;
                    $(
                        let valid: fn(&$payload) -> bool = $valid;
                        if !valid(&payload) {
                            return None;
                        }
                    )?
                    Some(Payload::$event(payload))
                })+
            }
        }

        pub fn visit_payloads(visitor: &mut impl PayloadVisitor) {
            $(visitor.visit::<$payload>(EventType::$event);)+
        }
    };
}

events! {
    ItemAdded "itemAdded" ItemAdded;
    ItemReviewed "itemReviewed" ItemReviewed;
    ReviewAmended "reviewAmended" ReviewAmended;
    ItemUpdated "itemUpdated" ItemUpdated;
    ItemDeleted "itemDeleted" ItemDeleted;
    ChallengeAdded "challengeAdded" ChallengeAdded;
    ChallengeServed "challengeServed" ChallengeServed;
    ChallengeReported "challengeReported" ChallengeReported;
    ResultLogged "resultLogged" ChallengeResult;
    ProfileUpdated "profileUpdated" Profile;
    TextAdded "textAdded" TextAdded => TextAdded::is_valid;
    TextDeleted "textDeleted" TextDeleted;
    WordMarked "wordMarked" WordMarked;
    WordLookedUp "wordLookedUp" WordLookedUp;
    ConversationStarted "conversationStarted" Conversation;
    TurnAdded "turnAdded" ConversationExchange;
    ConversationDeleted "conversationDeleted" ConversationDeleted;
    ResultOverturned "resultOverturned" ResultOverturned;
    Studied "studied" Studied;
    TextRevised "textRevised" TextRevised => |p| is_object_hash(&p.content);
    TextbookAdded "textbookAdded" TextbookAdded => |p| is_object_hash(&p.content);
    TextbookDeleted "textbookDeleted" TextbookDeleted;
    TextMediaSet "textMediaSet" TextMediaSet => |p| valid_media(&p.media);
    CharacterPracticed "characterPracticed" CharacterPracticed => CharacterPracticed::is_valid;
    CardReviewed "cardReviewed" CardReviewed => CardReviewed::is_valid;
    CardReviewUndone "cardReviewUndone" CardReviewUndone;
    CardStatusSet "cardStatusSet" CardStatusSet => |p| CardId::parse(&p.card).is_some();
    ReviewSettingsSet "reviewSettingsSet" ReviewSettings => ReviewSettings::is_valid;
}

/* ---- Payloads ------------------------------------------------------------- */

/// A word, content only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ItemAddedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ItemAdded {
    pub id: String,
    pub kind: ItemKind,
    pub term: String,
    pub meaning: String,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub romanization: Option<String>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub notes: Option<String>,
    pub introduced_at: f64,
}

/// Legacy, no longer written: folds as a `read` card review.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ItemReviewedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ItemReviewed {
    pub device: String,
    pub at: f64,
    pub item_id: String,
    pub grade: f64,
}

/// Legacy, no longer written: replaces the `itemReviewed` whose `at` it names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ReviewAmendedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ReviewAmended {
    pub device: String,
    pub at: f64,
    pub item_id: String,
    pub grade: f64,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub replaces: Option<f64>,
}

/// The mutable fields of an item; a patch names only those it sets.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
pub struct ItemFields {
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub term: Option<String>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub meaning: Option<String>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub romanization: Option<String>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub notes: Option<String>,
}

/// The item columns a patch can touch, in the order of `ItemFields::set`.
pub const PATCHABLE_COLUMNS: [&str; 4] = ["term", "meaning", "romanization", "notes"];

impl ItemFields {
    /// `(column, value)` for every field the patch names, in `PATCHABLE_COLUMNS` order.
    pub fn set(&self) -> Vec<(&'static str, &str)> {
        let values: [&Option<String>; 4] =
            [&self.term, &self.meaning, &self.romanization, &self.notes];
        PATCHABLE_COLUMNS
            .into_iter()
            .zip(values)
            .filter_map(|(column, value)| value.as_deref().map(|v| (column, v)))
            .collect()
    }
}

/// A patch of the mutable fields, folded per field by `(at, device)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ItemUpdatedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ItemUpdated {
    pub item_id: String,
    pub fields: ItemFields,
}

/// Tombstone: the item, its cards and their reviews go, and the id never returns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ItemDeletedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ItemDeleted {
    pub item_id: String,
}

/// Immutable challenge content and its pool metadata.
/// `challenge` is unvalidated, since a schema would strip fields it does not know.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ChallengeAddedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ChallengeAdded {
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[ts(type = "unknown")]
    pub challenge: Option<Value>,
    pub generated_at: f64,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub topic: Option<String>,
}

/// One serve; `timesServed` counts these.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ChallengeServedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ChallengeServed {
    pub challenge_id: String,
    pub at: f64,
}

/// The challenge is never served again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ChallengeReportedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ChallengeReported {
    pub challenge_id: String,
}

/// A text arrives, with exactly one of `segments` (inline, legacy) and `content`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "TextAddedPayload")]
#[serde(rename_all = "camelCase")]
pub struct TextAdded {
    pub id: String,
    pub title: String,
    pub source: TextSource,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub topic: Option<String>,
    /// The body inline: one segment per cue or per paragraph.
    #[serde(
        default,
        alias = "sentences",
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub segments: Option<Vec<Segment>>,
    /// The body as an object: `sha256:<64 lowercase hex>`.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub content: Option<String>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub media: Option<ReadingMedia>,
    pub created_at: f64,
}

impl TextAdded {
    /// One body, inline or by a well-formed hash — never both, never neither.
    /// One body, inline or by a well-formed hash: never both, never neither.
    pub fn is_valid(&self) -> bool {
        match (&self.segments, &self.content) {
            (Some(_), None) => true,
            (None, Some(hash)) => is_object_hash(hash),
            _ => false,
        }
    }

    /// The one recording a `textAdded` names: YouTube if any, since it plays on
    /// every device. The rest goes in a `textMediaSet`.
    pub fn first_media(media: &[ReadingMedia]) -> Option<ReadingMedia> {
        media
            .iter()
            .find(|m| matches!(m, ReadingMedia::Youtube { .. }))
            .or(media.first())
            .cloned()
    }

    /// The payload of a text whose body is the object `content`.
    pub fn by_reference(text: &ReadingText, content: String) -> TextAdded {
        TextAdded {
            id: text.id.clone(),
            title: text.title.clone(),
            source: text.source,
            topic: text.topic.clone(),
            segments: None,
            content: Some(content),
            media: TextAdded::first_media(&text.media),
            created_at: text.created_at,
        }
    }
}

/// A text's body replaced by another object; the last writer wins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "TextRevisedPayload")]
#[serde(rename_all = "camelCase")]
pub struct TextRevised {
    pub text_id: String,
    /// The new body: `sha256:<64 lowercase hex>`.
    pub content: String,
}

/// A text's recordings replaced whole; the last writer wins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "TextMediaSetPayload")]
#[serde(rename_all = "camelCase")]
pub struct TextMediaSet {
    pub text_id: String,
    pub media: Vec<ReadingMedia>,
}

/// Tombstone: the text goes, and the id never returns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "TextDeletedPayload")]
#[serde(rename_all = "camelCase")]
pub struct TextDeleted {
    pub text_id: String,
}

/// Legacy, no longer written or shown; typed so the relay learns its object's owner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "TextbookAddedPayload")]
#[serde(rename_all = "camelCase")]
pub struct TextbookAdded {
    pub id: String,
    pub title: String,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub file_name: Option<String>,
    /// The chapters as an object: `sha256:<64 lowercase hex>`.
    pub content: String,
    pub created_at: f64,
}

/// A textbook's tombstone, typed so the relay retires its object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "TextbookDeletedPayload")]
#[serde(rename_all = "camelCase")]
pub struct TextbookDeleted {
    pub textbook_id: String,
}

/// "I know this word", or the mark taken back; the last writer wins per term.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "WordMarkedPayload")]
pub struct WordMarked {
    pub term: String,
    pub known: bool,
}

/// The learner opened a word's card in a text. `itemId` is set when it was tracked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "WordLookedUpPayload")]
#[serde(rename_all = "camelCase")]
pub struct WordLookedUp {
    pub term: String,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub item_id: Option<String>,
    pub text_id: String,
}

/// Tombstone: the conversation and its turns go, and the id never returns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ConversationDeletedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ConversationDeleted {
    pub conversation_id: String,
}

/// A wrong answer that should have counted, named by its challenge and `at`, so
/// it can arrive first. The difficulty model replays the answer at `verdict`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ResultOverturnedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ResultOverturned {
    pub challenge_id: String,
    /// The overturned answer's own `at`.
    pub answered_at: f64,
    pub verdict: Verdict,
}

/// One closed span of active study, `[at, at + ms]` by the envelope's `at`.
/// A textbook span names no text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "StudiedPayload")]
#[serde(rename_all = "camelCase")]
pub struct Studied {
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub text_id: Option<String>,
    /// Absent is a text, as every span written before textbooks counted.
    #[serde(default, skip_serializing_if = "StudySource::is_text")]
    #[ts(as = "Option<StudySource>", optional)]
    pub source: StudySource,
    /// Active milliseconds.
    pub ms: f64,
}

/// Legacy, no longer written: folds as a `write` card review.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "CharacterPracticedPayload")]
#[serde(rename_all = "camelCase")]
pub struct CharacterPracticed {
    pub character: String,
    pub level: u8,
    pub mistakes: u32,
    pub hinted: bool,
    pub item_id: String,
    pub word: String,
}

impl CharacterPracticed {
    pub fn is_valid(&self) -> bool {
        single_han(&self.character).is_some() && self.level < WRITING_LEVELS
    }
}

/// One graded review of one card. A `write` card adds the writer's facts;
/// `legacy` marks a review from an old export.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "CardReviewedPayload")]
#[serde(rename_all = "camelCase")]
pub struct CardReviewed {
    pub card: String,
    pub grade: f64,
    pub duration_ms: f64,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub legacy: Option<bool>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub level: Option<u8>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mistakes: Option<u32>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub hinted: Option<bool>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub item_id: Option<String>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub word: Option<String>,
}

impl CardReviewed {
    /// A review with no writer's facts.
    pub fn of(card: &CardId, grade: f64, duration_ms: f64) -> CardReviewed {
        CardReviewed {
            card: card.id(),
            grade,
            duration_ms,
            legacy: None,
            level: None,
            mistakes: None,
            hinted: None,
            item_id: None,
            word: None,
        }
    }

    pub fn card_id(&self) -> Option<CardId> {
        CardId::parse(&self.card)
    }

    /// A character review's facts, all of them, or `None`.
    pub fn written(&self) -> Option<Written> {
        Some(Written {
            level: self.level?,
            mistakes: self.mistakes?,
            hinted: self.hinted?,
        })
    }

    /// A known card, a grade 1 to 4, a finite duration, and for a character
    /// card every fact.
    pub fn is_valid(&self) -> bool {
        let Some(card) = self.card_id() else {
            return false;
        };
        let facts = match card.template {
            Template::Build | Template::Write => {
                self.item_id.is_some()
                    && self.word.is_some()
                    && self.written().is_some_and(|w| w.level < WRITING_LEVELS)
            }
            _ => true,
        };
        [1.0, 2.0, 3.0, 4.0].contains(&self.grade)
            && self.duration_ms.is_finite()
            && self.duration_ms >= 0.0
            && facts
    }
}

/// Takes one `cardReviewed` out of its card's fold, whenever either arrives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "CardReviewUndonePayload")]
#[serde(rename_all = "camelCase")]
pub struct CardReviewUndone {
    /// The `cardReviewed`'s event id.
    pub review_id: String,
}

/// A card's status; last writer wins by `(at, device, event id)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "CardStatusSetPayload")]
#[serde(rename_all = "camelCase")]
pub struct CardStatusSet {
    pub card: String,
    pub status: CardStatus,
}

/* ---- Envelope ------------------------------------------------------------- */

/// One row as the log, push and export hold it: the payload uninterpreted, so a
/// newer build's event survives a round trip through this one.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(rename = "LogRow")]
pub struct RawEvent {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub at: f64,
    pub device: String,
    #[ts(type = "unknown")]
    pub payload: Value,
}

/// One event this build understands, ready for a merge rule.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SyncEvent {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: EventType,
    pub at: f64,
    pub device: String,
    /// The language library this fact belongs to.
    #[serde(skip)]
    pub profile_id: String,
    pub payload: Payload,
}

/// Wraps a fact of any library but the first. Its own type, so a build from
/// before profiles keeps the row without merging it into its one library.
pub const SCOPED_EVENT_TYPE: &str = "profileEvent";

/// The library of every unscoped event.
pub const PROFILE_ID: &str = "singleton";

/// Reads one row as far as the envelope. `None` only when it is not one.
pub fn parse_envelope(raw: &Value) -> Option<RawEvent> {
    let outer = raw.as_object()?;
    Some(RawEvent {
        id: outer.get("id")?.as_str()?.to_owned(),
        kind: outer.get("type")?.as_str()?.to_owned(),
        at: outer.get("at")?.as_f64()?,
        device: outer.get("device")?.as_str()?.to_owned(),
        // No payload accepts `null`, so a missing key never types.
        payload: outer.get("payload").cloned().unwrap_or(Value::Null),
    })
}

/// The typed event, or `None` for a type or payload this build does not know:
/// a row to skip, never one to drop from the log.
pub fn typed_event(raw: &RawEvent) -> Option<SyncEvent> {
    let (profile_id, kind, payload) = if raw.kind == SCOPED_EVENT_TYPE {
        let wrapper = raw.payload.as_object()?;
        let profile_id = wrapper.get("profileId")?.as_str()?.to_owned();
        let kind = EventType::from_name(wrapper.get("type")?.as_str()?)?;
        let payload = wrapper.get("payload").cloned().unwrap_or(Value::Null);
        (profile_id, kind, payload)
    } else {
        (
            PROFILE_ID.to_owned(),
            EventType::from_name(&raw.kind)?,
            raw.payload.clone(),
        )
    };
    Some(SyncEvent {
        id: raw.id.clone(),
        kind,
        at: raw.at,
        device: raw.device.clone(),
        profile_id,
        payload: parse_payload(kind, &payload)?,
    })
}

/// [`parse_envelope`] and [`typed_event`] in one step.
pub fn parse_event(raw: &Value) -> Option<SyncEvent> {
    typed_event(&parse_envelope(raw)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const HASH: &str = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    fn text_added(payload: Value) -> Value {
        json!({ "id": "e", "type": "textAdded", "at": 1, "device": "d", "payload": payload })
    }

    #[test]
    fn a_text_carries_exactly_one_body() {
        let base = json!({ "id": "t", "title": "T", "source": "imported", "createdAt": 1 });
        let with = |fields: Value| {
            let mut payload = base.clone();
            for (key, value) in fields.as_object().unwrap() {
                payload[key] = value.clone();
            }
            parse_event(&text_added(payload))
        };
        assert!(with(json!({ "segments": [{ "text": "s" }] })).is_some());
        assert!(with(json!({ "content": HASH })).is_some());
        assert!(
            with(json!({ "segments": [], "content": HASH })).is_none(),
            "both"
        );
        assert!(with(json!({})).is_none(), "neither");
        assert!(
            with(json!({ "content": "sha256:ABC" })).is_none(),
            "a malformed hash"
        );
        assert!(
            with(json!({ "content": HASH.to_uppercase() })).is_none(),
            "one spelling per hash"
        );
    }

    #[test]
    fn a_legacy_text_still_reads_its_sentences_as_segments() {
        let event = parse_event(&text_added(json!({
            "id": "t", "title": "T", "source": "generated", "createdAt": 1,
            "sentences": [{ "text": "你好。", "reading": "nǐ hǎo", "translation": "hi" }],
            "glossary": []
        })))
        .expect("the old shape parses");
        let Payload::TextAdded(text) = event.payload else {
            panic!("a textAdded");
        };
        assert_eq!(text.segments.unwrap()[0].text, "你好。");
        assert_eq!(text.content, None);
    }

    #[test]
    fn a_revision_names_a_well_formed_object() {
        let revised = |content: &str| {
            parse_event(&json!({
                "id": "e", "type": "textRevised", "at": 1, "device": "d",
                "payload": { "textId": "t", "content": content }
            }))
        };
        assert!(revised(HASH).is_some());
        assert!(revised("sha256:nope").is_none());
        // Scoped like every other type.
        let scoped = json!({
            "id": "e", "type": "profileEvent", "at": 1, "device": "d",
            "payload": { "profileId": "p", "type": "textRevised", "payload": { "textId": "t", "content": HASH } }
        });
        let event = parse_event(&scoped).expect("a scoped revision parses");
        assert_eq!(
            (event.kind, event.profile_id.as_str()),
            (EventType::TextRevised, "p")
        );
    }

    /// One raw payload per type with every optional field present. Add a field
    /// to a type, add it here.
    fn full_payloads() -> Vec<(EventType, Value)> {
        let line = json!({ "text": "你好", "reading": "nǐ hǎo" });
        vec![
            (
                EventType::ItemAdded,
                json!({ "id": "i", "kind": "vocab", "term": "t", "meaning": "m", "romanization": "r", "notes": "n", "introducedAt": 1 }),
            ),
            (
                EventType::ItemReviewed,
                json!({ "device": "d", "at": 2, "itemId": "i", "grade": 3 }),
            ),
            (
                EventType::ReviewAmended,
                json!({ "device": "d", "at": 3, "itemId": "i", "grade": 4, "replaces": 2 }),
            ),
            (
                EventType::ItemUpdated,
                json!({ "itemId": "i", "fields": { "term": "t", "meaning": "m", "romanization": "r", "notes": "n" } }),
            ),
            (EventType::ItemDeleted, json!({ "itemId": "i" })),
            (
                EventType::ChallengeAdded,
                json!({ "challenge": { "id": "c", "type": "cloze", "anything": [1, 2] }, "generatedAt": 5, "topic": "food" }),
            ),
            (
                EventType::ChallengeServed,
                json!({ "challengeId": "c", "at": 6 }),
            ),
            (EventType::ChallengeReported, json!({ "challengeId": "c" })),
            (
                EventType::ResultLogged,
                json!({ "challengeId": "c", "verdict": "almost", "answerGiven": "a", "at": 7, "shown": "pick-6" }),
            ),
            (
                EventType::ProfileUpdated,
                json!({ "nativeLanguage": "en", "targetLanguage": "zh", "nativeLanguageTag": "en", "targetLanguageTag": "zh-CN", "level": "beginner", "interests": ["food"], "about": "me", "model": "m", "createdAt": 8, "aim": "harder" }),
            ),
            (
                EventType::TextAdded,
                json!({
                    "id": "t", "title": "T", "source": "imported", "topic": "x",
                    "segments": [{ "text": "s", "start": 0, "end": 1200 }],
                    "media": { "kind": "file", "name": "a.mp4", "type": "video/mp4" },
                    "createdAt": 9
                }),
            ),
            // The other body: by reference. `segments` and `content` are each
            // optional but never together, so the two shapes are two rows.
            (
                EventType::TextAdded,
                json!({
                    "id": "t", "title": "T", "source": "generated", "topic": "x",
                    "content": HASH,
                    "media": { "kind": "youtube", "videoId": "v" },
                    "createdAt": 9
                }),
            ),
            (
                EventType::TextRevised,
                json!({ "textId": "t", "content": HASH }),
            ),
            (EventType::TextDeleted, json!({ "textId": "t" })),
            (EventType::WordMarked, json!({ "term": "w", "known": true })),
            (
                EventType::WordLookedUp,
                json!({ "term": "w", "itemId": "i", "textId": "t" }),
            ),
            (
                EventType::ConversationStarted,
                json!({
                    "id": "c", "scenario": {
                        "setting": "s", "teacherRole": "tr", "learnerRole": "lr", "firstSpeaker": "teacher",
                        "opener": line, "openerTranslation": "hi"
                    },
                    "topic": "x", "createdAt": 10
                }),
            ),
            (
                EventType::TurnAdded,
                json!({
                    "conversationId": "c", "index": 1,
                    "learner": { "role": "learner", "text": "l", "heard": line, "correction": { "corrected": line, "note": "n" } },
                    "teacher": { "role": "teacher", "reply": line, "translation": "t", "actions": [{ "tool": "add_words", "summary": "s", "ok": true }] }
                }),
            ),
            (
                EventType::ConversationDeleted,
                json!({ "conversationId": "c" }),
            ),
            (
                EventType::ResultOverturned,
                json!({ "challengeId": "c", "answeredAt": 7, "verdict": "correct" }),
            ),
            (EventType::Studied, json!({ "textId": "t", "ms": 90000 })),
            (
                EventType::Studied,
                json!({ "source": "textbook", "ms": 90000 }),
            ),
            (
                EventType::TextbookAdded,
                json!({ "id": "b", "title": "HSK 1", "fileName": "hsk1.pdf", "content": HASH, "createdAt": 11 }),
            ),
            (EventType::TextbookDeleted, json!({ "textbookId": "b" })),
            (
                EventType::TextMediaSet,
                json!({ "textId": "t", "media": [
                    { "kind": "youtube", "videoId": "v" },
                    { "kind": "file", "name": "a.mp4", "type": "video/mp4" }
                ] }),
            ),
            (
                EventType::CharacterPracticed,
                json!({ "character": "学", "level": 2, "mistakes": 1, "hinted": false, "itemId": "i", "word": "学生" }),
            ),
            (
                EventType::CardReviewed,
                json!({ "card": "write:学", "grade": 3, "durationMs": 4000, "legacy": true, "level": 2, "mistakes": 0, "hinted": false, "itemId": "i", "word": "学生" }),
            ),
            (EventType::CardReviewUndone, json!({ "reviewId": "e" })),
            (
                EventType::CardStatusSet,
                json!({ "card": "recall:i", "status": "suspended" }),
            ),
            (
                EventType::ReviewSettingsSet,
                json!({
                    "templates": {
                        "read": { "entry": 0, "retention": 0.9 },
                        "script": { "entry": 5, "retention": 0.9 },
                        "recall": { "entry": "off", "retention": 0.85 },
                        "listen": { "entry": 3, "retention": 0.9 },
                        "write": { "entry": 7, "retention": 0.9 }
                    },
                    "decks": {
                        "words": { "newPerDay": 20, "reviewsPerDay": 100, "reviewOrder": "strongest" },
                        "writing": { "newPerDay": 5 }
                    }
                }),
            ),
        ]
    }

    #[test]
    fn a_practice_names_one_han_character_on_the_ladder() {
        let practiced = |character: &str, level: u8| {
            parse_event(&json!({
                "id": "e", "type": "characterPracticed", "at": 1, "device": "d",
                "payload": { "character": character, "level": level, "mistakes": 0, "hinted": false, "itemId": "i", "word": "学生" }
            }))
        };
        assert!(practiced("学", 0).is_some());
        assert!(practiced("学", 3).is_some());
        assert!(practiced("学", 4).is_none(), "off the ladder");
        assert!(practiced("学生", 0).is_none(), "two characters");
        assert!(practiced("a", 0).is_none(), "not Han");
    }

    #[test]
    fn a_card_review_names_a_card_that_exists() {
        let reviewed = |payload: Value| {
            parse_event(
                &json!({ "id": "e", "type": "cardReviewed", "at": 1, "device": "d", "payload": payload }),
            )
        };
        assert!(reviewed(json!({ "card": "read:i", "grade": 1, "durationMs": 0 })).is_some());
        assert!(
            reviewed(json!({ "card": "speak:i", "grade": 1, "durationMs": 0 })).is_none(),
            "no such template"
        );
        assert!(
            reviewed(json!({ "card": "read:i", "grade": 5, "durationMs": 0 })).is_none(),
            "grade"
        );
        assert!(
            reviewed(json!({ "card": "write:学生", "grade": 3, "durationMs": 0, "level": 2, "mistakes": 0, "hinted": false, "itemId": "i", "word": "学生" })).is_none(),
            "two characters"
        );
        assert!(
            reviewed(json!({ "card": "write:学", "grade": 3, "durationMs": 0 })).is_none(),
            "no facts"
        );
        assert!(
            reviewed(json!({ "card": "write:学", "grade": 3, "durationMs": 0, "level": 4, "mistakes": 0, "hinted": false, "itemId": "i", "word": "学生" })).is_none(),
            "off the ladder"
        );
        let status = |card: &str, status: &str| {
            parse_event(
                &json!({ "id": "e", "type": "cardStatusSet", "at": 1, "device": "d", "payload": { "card": card, "status": status } }),
            )
        };
        assert!(status("listen:i", "active").is_some());
        assert!(status("listen:i", "paused").is_none());
        assert!(status("hear:i", "active").is_none());
    }

    #[test]
    fn a_media_set_holds_at_most_one_of_each_kind() {
        let set = |media: Value| {
            parse_event(&json!({
                "id": "e", "type": "textMediaSet", "at": 1, "device": "d",
                "payload": { "textId": "t", "media": media }
            }))
        };
        assert!(set(json!([])).is_some(), "none");
        assert!(set(json!([{ "kind": "file", "name": "a.mp4" }])).is_some());
        assert!(
            set(json!([{ "kind": "youtube", "videoId": "a" }, { "kind": "youtube", "videoId": "b" }]))
                .is_none(),
            "two links"
        );
        assert!(
            set(json!([{ "kind": "file", "name": "a" }, { "kind": "file", "name": "b" }]))
                .is_none(),
            "two files"
        );
        assert!(
            set(json!({ "kind": "file", "name": "a" })).is_none(),
            "not a list"
        );
    }

    #[test]
    fn a_textbook_names_a_well_formed_object() {
        let added = |content: Value| {
            json!({ "id": "e", "type": "textbookAdded", "at": 1, "device": "d",
                    "payload": { "id": "b", "title": "T", "content": content, "createdAt": 1 } })
        };
        assert!(parse_event(&added(json!(HASH))).is_some());
        assert!(parse_event(&added(json!("sha256:short"))).is_none());
        assert!(parse_event(&added(json!(HASH.to_uppercase()))).is_none());
    }

    #[test]
    fn a_studied_span_is_a_text_unless_it_says_textbook() {
        let studied = |payload: Value| {
            let raw =
                json!({ "id": "e", "type": "studied", "at": 1, "device": "d", "payload": payload });
            parse_event(&raw).map(|event| event.payload)
        };
        let old = Studied {
            text_id: Some("t".into()),
            source: StudySource::Text,
            ms: 90000.0,
        };
        assert_eq!(
            studied(json!({ "textId": "t", "ms": 90000 })),
            Some(Payload::Studied(old.clone()))
        );
        assert_eq!(
            studied(json!({ "textId": "t", "source": "text", "ms": 90000 })),
            Some(Payload::Studied(old))
        );
        assert_eq!(
            studied(json!({ "source": "textbook", "ms": 90000 })),
            Some(Payload::Studied(Studied {
                text_id: None,
                source: StudySource::Textbook,
                ms: 90000.0,
            }))
        );
        assert!(studied(json!({ "source": "pdf", "ms": 90000 })).is_none());
        assert!(studied(json!({ "textId": null, "ms": 90000 })).is_none());
    }

    #[test]
    fn every_type_is_covered() {
        let covered: Vec<EventType> = full_payloads().into_iter().map(|(t, _)| t).collect();
        for kind in EventType::ALL {
            assert!(covered.contains(&kind), "{kind:?} has no full payload");
        }
    }

    /// `value` with every whole-valued number as an integer: an `f64` field
    /// writes `1.0`.
    fn integral(value: Value) -> Value {
        match value {
            Value::Number(n) => match n.as_f64() {
                Some(f) if f.fract() == 0.0 && f.abs() < 9e15 => Value::from(f as i64),
                _ => Value::Number(n),
            },
            Value::Array(items) => Value::Array(items.into_iter().map(integral).collect()),
            Value::Object(entries) => {
                Value::Object(entries.into_iter().map(|(k, v)| (k, integral(v))).collect())
            }
            other => other,
        }
    }

    #[test]
    fn parse_event_round_trips_every_field() {
        // The raw rows are integer-valued, as the old JavaScript core wrote
        // them and as every device's log still holds them: they must parse.
        for (kind, payload) in full_payloads() {
            let raw = json!({ "id": "e", "type": kind.as_str(), "at": 1, "device": "d", "payload": payload });
            let event = parse_event(&raw).unwrap_or_else(|| panic!("{kind:?} did not parse"));
            let back: Value =
                serde_json::from_str(&serde_json::to_string(&event).unwrap()).unwrap();
            assert_eq!(integral(back), raw, "{kind:?} lost or changed a field");
            assert_eq!(event.kind, kind);
            assert_eq!(event.payload.kind(), kind);
        }
    }

    #[test]
    fn rejects_what_zod_rejects() {
        let base = |payload: Value| json!({ "id": "e", "type": "itemAdded", "at": 1, "device": "d", "payload": payload });
        let ok =
            json!({ "id": "i", "kind": "vocab", "term": "t", "meaning": "m", "introducedAt": 1 });
        assert!(parse_event(&base(ok.clone())).is_some());

        let mut null_notes = ok.clone();
        null_notes["notes"] = Value::Null;
        assert!(
            parse_event(&base(null_notes)).is_none(),
            "null is not undefined"
        );

        let mut grammar = ok.clone();
        grammar["kind"] = json!("grammar");
        let grammar = base(grammar);
        let kept = serde_json::to_value(parse_event(&grammar).expect("a legacy kind")).unwrap();
        assert_eq!(integral(kept), grammar, "a legacy kind is never rewritten");

        let mut bad_kind = ok.clone();
        bad_kind["kind"] = json!("noun");
        assert!(parse_event(&base(bad_kind)).is_none(), "enum");

        let mut string_at = ok;
        string_at["introducedAt"] = json!("1");
        assert!(
            parse_event(&base(string_at)).is_none(),
            "a string is not a number"
        );

        let unknown =
            json!({ "id": "e", "type": "itemRenamed", "at": 1, "device": "d", "payload": {} });
        assert!(parse_event(&unknown).is_none(), "unknown type");

        let no_payload = json!({ "id": "e", "type": "itemDeleted", "at": 1, "device": "d" });
        assert!(
            parse_event(&no_payload).is_none(),
            "an absent payload fails its schema"
        );
    }

    #[test]
    fn strips_unknown_payload_fields_but_keeps_the_challenge_verbatim() {
        let raw = json!({
            "id": "e", "type": "challengeAdded", "at": 1, "device": "d",
            "payload": { "challenge": { "id": "c", "type": "cloze", "extra": { "deep": true } }, "generatedAt": 1, "surprise": 1 }
        });
        let event = parse_event(&raw).unwrap();
        let payload = serde_json::to_value(&event.payload).unwrap();
        assert_eq!(payload.get("surprise"), None);
        assert_eq!(payload["challenge"]["extra"]["deep"], json!(true));
    }
}
