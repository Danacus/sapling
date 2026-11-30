//! The event model: immutable facts, and the only thing sync moves.
//!
//! The envelope `id` is the set-union key — an id already in `events` is never
//! materialised twice — so no payload carries an id of its own. `at` is when
//! the learner did the thing, and doubles as the last-write-wins input for the
//! overwrites (`profileUpdated`, `wordMarked`, `textRevised`, `textMediaSet`,
//! `cardStatusSet`, `reviewSettingsSet`), the per-field fold of `itemUpdated`
//! and the per-card fold of its reviews (`cardReviewed`, and the legacy
//! `itemReviewed` and `characterPracticed`, `docs/cards.md`); every other rule
//! is order-independent by construction.
//!
//! A text's body is content, not a fact: a new `textAdded` names it by hash
//! (`content`, an object — `objects.rs`) rather than carrying it, and
//! `textRevised` points the text at another one. The inline `segments` every
//! older `textAdded` carries still read exactly as they always did.
//! Payload shapes are what v3 export files on disk contain.
//!
//! These structs are the schemas, with serde standing in for zod, and the
//! source of `src/lib/db/events.ts`'s types (`pnpm core:types`; a payload is
//! `<Name>Payload` there). The envelope is `{ id, type, at, device, payload }`, unknown fields
//! inside a payload are stripped, and an optional field that is present must
//! have a value — `null` is not `undefined`. [`parse_event`] is the gate every
//! row off sync or out of a backup file passes *into the merge rules*; a local
//! commit never goes through it.
//!
//! **An unknown type or a payload that will not parse costs the rule, not the
//! row.** [`parse_envelope`] reads the envelope alone and keeps the payload as
//! it arrived, so the log stores what a newer build wrote and push and export
//! ship it back verbatim; [`typed_event`] is the second half, and only the
//! materializer needs it.
//!
//! **A payload struct must name every optional field of the type it carries.**
//! Serde drops what a struct does not declare exactly as zod does, and the
//! field then works on the device that wrote it and vanishes on the one it
//! arrives at. `parse_event(raw) == raw`, field for field, is the test; the
//! TypeScript type follows the struct because it is generated from it.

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

/// Every kind of fact the log holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum EventType {
    ItemAdded,
    ItemReviewed,
    ReviewAmended,
    ItemUpdated,
    ItemDeleted,
    ChallengeAdded,
    ChallengeServed,
    ChallengeReported,
    ResultLogged,
    ProfileUpdated,
    TextAdded,
    TextDeleted,
    WordMarked,
    WordLookedUp,
    ConversationStarted,
    TurnAdded,
    ConversationDeleted,
    ResultOverturned,
    Studied,
    TextRevised,
    TextbookAdded,
    TextbookDeleted,
    TextMediaSet,
    CharacterPracticed,
    CardReviewed,
    CardReviewUndone,
    CardStatusSet,
    ReviewSettingsSet,
}

impl EventType {
    pub const ALL: [EventType; 28] = [
        EventType::ItemAdded,
        EventType::ItemReviewed,
        EventType::ReviewAmended,
        EventType::ItemUpdated,
        EventType::ItemDeleted,
        EventType::ChallengeAdded,
        EventType::ChallengeServed,
        EventType::ChallengeReported,
        EventType::ResultLogged,
        EventType::ProfileUpdated,
        EventType::TextAdded,
        EventType::TextDeleted,
        EventType::WordMarked,
        EventType::WordLookedUp,
        EventType::ConversationStarted,
        EventType::TurnAdded,
        EventType::ConversationDeleted,
        EventType::ResultOverturned,
        EventType::Studied,
        EventType::TextRevised,
        EventType::TextbookAdded,
        EventType::TextbookDeleted,
        EventType::TextMediaSet,
        EventType::CharacterPracticed,
        EventType::CardReviewed,
        EventType::CardReviewUndone,
        EventType::CardStatusSet,
        EventType::ReviewSettingsSet,
    ];

    /// The wire name — the `type` column.
    pub fn as_str(self) -> &'static str {
        match self {
            EventType::ItemAdded => "itemAdded",
            EventType::ItemReviewed => "itemReviewed",
            EventType::ReviewAmended => "reviewAmended",
            EventType::ItemUpdated => "itemUpdated",
            EventType::ItemDeleted => "itemDeleted",
            EventType::ChallengeAdded => "challengeAdded",
            EventType::ChallengeServed => "challengeServed",
            EventType::ChallengeReported => "challengeReported",
            EventType::ResultLogged => "resultLogged",
            EventType::ProfileUpdated => "profileUpdated",
            EventType::TextAdded => "textAdded",
            EventType::TextDeleted => "textDeleted",
            EventType::WordMarked => "wordMarked",
            EventType::WordLookedUp => "wordLookedUp",
            EventType::ConversationStarted => "conversationStarted",
            EventType::TurnAdded => "turnAdded",
            EventType::ConversationDeleted => "conversationDeleted",
            EventType::ResultOverturned => "resultOverturned",
            EventType::Studied => "studied",
            EventType::TextRevised => "textRevised",
            EventType::TextbookAdded => "textbookAdded",
            EventType::TextbookDeleted => "textbookDeleted",
            EventType::TextMediaSet => "textMediaSet",
            EventType::CharacterPracticed => "characterPracticed",
            EventType::CardReviewed => "cardReviewed",
            EventType::CardReviewUndone => "cardReviewUndone",
            EventType::CardStatusSet => "cardStatusSet",
            EventType::ReviewSettingsSet => "reviewSettingsSet",
        }
    }

    /// The type for a wire name, or `None` for one this build does not know.
    pub fn from_name(name: &str) -> Option<EventType> {
        EventType::ALL.into_iter().find(|t| t.as_str() == name)
    }
}

/* -------------------------------------------------------------------------- */
/* Payloads                                                                    */
/* -------------------------------------------------------------------------- */

/// Item content only. The card is computed from the reviews that follow.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ItemAddedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ItemAdded {
    pub id: String,
    pub kind: ItemKind,
    pub term: String,
    pub meaning: String,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub romanization: Option<String>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub notes: Option<String>,
    pub introduced_at: f64,
}

/// A legacy review: no device writes one any more. It folds as a `read` card
/// review marked legacy (`docs/cards.md`). Identity is `(itemId, at, device)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ItemReviewedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ItemReviewed {
    pub device: String,
    pub at: f64,
    pub item_id: String,
    pub grade: f64,
}

/// A legacy re-grade, no longer written: it replaces the `itemReviewed` whose
/// `at` `replaces` names. `replaces` names the `at` of the review it displaced.
///
/// The same fields as `ItemReviewed`, and so the same identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ReviewAmendedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ReviewAmended {
    pub device: String,
    pub at: f64,
    pub item_id: String,
    pub grade: f64,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub replaces: Option<f64>,
}

/// The mutable fields of an item; identity and birth date are not among them.
/// A patch names only the fields it sets.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, TS)]
pub struct ItemFields {
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub term: Option<String>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub meaning: Option<String>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub romanization: Option<String>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub notes: Option<String>,
}

/// The item columns a patch can touch, in application order. `refold_patches`
/// in `materialize.rs` rewrites the same columns from a fresh `itemAdded`, so
/// this is the one place the list lives rather than two that can drift apart.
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

/// Tombstone. The item and its reviews go, and the id can never come back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ItemDeletedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ItemDeleted {
    pub item_id: String,
}

/// Immutable challenge content plus its pool metadata.
///
/// `challenge` is unvalidated on purpose, as `z.unknown()` is: the producer
/// validated it at generation time, and a schema here would strip the fields it
/// did not know. `z.unknown()` also accepts an absent key, which is why this is
/// an `Option` rather than a required `Value`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ChallengeAddedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ChallengeAdded {
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    #[ts(type = "unknown")]
    pub challenge: Option<Value>,
    pub generated_at: f64,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub topic: Option<String>,
}

/// One serve. `timesServed` counts distinct such events.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ChallengeServedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ChallengeServed {
    pub challenge_id: String,
    pub at: f64,
}

/// Permanent exclusion. A sticky boolean, so it needs no ordering data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ChallengeReportedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ChallengeReported {
    pub challenge_id: String,
}

/// A text arrives: its title, source and media, and its body — **exactly one**
/// of `segments` (the body inline, as every `textAdded` written before
/// content objects carries it) or `content` (the hash of a [`TextContent`]
/// object, which every new text is written with).
///
/// Both are optional to serde so either shape parses; [`TextAdded::is_valid`]
/// is what refuses both and neither, and [`parse_payload`] applies it, so a
/// payload with both costs its rule like any other that will not parse. The
/// legacy `sentences` alias reads as `segments`, exactly as it did on
/// [`ReadingText`].
///
/// [`TextContent`]: crate::objects::TextContent
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "TextAddedPayload")]
#[serde(rename_all = "camelCase")]
pub struct TextAdded {
    pub id: String,
    pub title: String,
    pub source: TextSource,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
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
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub content: Option<String>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub media: Option<ReadingMedia>,
    pub created_at: f64,
}

impl TextAdded {
    /// One body, inline or by a well-formed hash — never both, never neither.
    pub fn is_valid(&self) -> bool {
        match (&self.segments, &self.content) {
            (Some(_), None) => true,
            (None, Some(hash)) => is_object_hash(hash),
            _ => false,
        }
    }

    /// The one recording a `textAdded` names: YouTube where there is one,
    /// since it plays on every device. The rest goes in a `textMediaSet`.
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

/// A text's body replaced by another object. Last write by `(at, device,
/// event id)` wins — the envelope `at`, then the device as `itemUpdated`
/// breaks a tie, then the event id so two revisions in one millisecond on one
/// device still agree everywhere. A revision of a text that was deleted, or
/// that this device never saw added, is inert and stays in the log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "TextRevisedPayload")]
#[serde(rename_all = "camelCase")]
pub struct TextRevised {
    pub text_id: String,
    /// The new body: `sha256:<64 lowercase hex>`.
    pub content: String,
}

/// A text's recordings replaced whole: the list a read shows from now on, at
/// most one of each kind ([`valid_media`]; a list that breaks it will not
/// parse), empty for none. Last write wins by `(at, device, event id)` as
/// `textRevised` breaks ties; a set on a deleted or unknown text is inert and
/// stays in the log. A build that predates the type shows the `textAdded`
/// media.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "TextMediaSetPayload")]
#[serde(rename_all = "camelCase")]
pub struct TextMediaSet {
    pub text_id: String,
    pub media: Vec<ReadingMedia>,
}

/// Tombstone. The text goes, and the id can never come back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "TextDeletedPayload")]
#[serde(rename_all = "camelCase")]
pub struct TextDeleted {
    pub text_id: String,
}

/// A textbook, its chapters the object `content` names. Nothing writes or
/// materializes one; it stays typed so a logged row syncs and the relay learns
/// its object's owner (`object_refs`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "TextbookAddedPayload")]
#[serde(rename_all = "camelCase")]
pub struct TextbookAdded {
    pub id: String,
    pub title: String,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub file_name: Option<String>,
    /// The chapters as an object: `sha256:<64 lowercase hex>`.
    pub content: String,
    pub created_at: f64,
}

/// A textbook's tombstone, kept typed so the relay retires its object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "TextbookDeletedPayload")]
#[serde(rename_all = "camelCase")]
pub struct TextbookDeleted {
    pub textbook_id: String,
}

/// "I know this word" / "I don't". Last write by the envelope `at` wins, per term.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "WordMarkedPayload")]
pub struct WordMarked {
    pub term: String,
    pub known: bool,
}

/// The learner opened a word's card in a text — "I don't understand this".
///
/// Recorded although nothing reads it yet: a lookup on a *tracked* word is FSRS
/// evidence, and it is the one thing about a reading session that cannot be
/// reconstructed afterwards. `itemId` is present when the word was already in
/// the garden.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "WordLookedUpPayload")]
#[serde(rename_all = "camelCase")]
pub struct WordLookedUp {
    pub term: String,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub item_id: Option<String>,
    pub text_id: String,
}

/// Tombstone. The conversation and its turns go, and the id can never come back.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ConversationDeletedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ConversationDeleted {
    pub conversation_id: String,
}

/// An answer an escalation overturned: graded `wrong`, disputed, and the
/// model agreed it should have counted. It names the `resultLogged` it
/// overturns by content — its challenge and the `at` it was answered at — so
/// it can arrive before that answer and still find it, and says what the
/// answer counts as instead: `correct`, or `almost` where a gap the overturn
/// left alone was only almost. The difficulty model replays the answer at that
/// verdict, as if it had been accepted on the spot; the result row keeps what
/// was answered. A device whose build predates the type logs and skips it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "ResultOverturnedPayload")]
#[serde(rename_all = "camelCase")]
pub struct ResultOverturned {
    pub challenge_id: String,
    /// The overturned answer's own `at`.
    pub answered_at: f64,
    pub verdict: Verdict,
}

/// One continuous span of active study — reading a text or following its
/// recording, or reading in the textbook page viewer. The envelope `at` is
/// when the span *started*, and `ms` is how long it was active, so the span is
/// `[at, at + ms]` on the wall clock. Written once the span closes (idle,
/// paused, hidden, left, or capped), never while it runs, so a span is one
/// immutable fact and every device folds the same minutes out of it. A
/// textbook span names no document: the page viewer stores nothing. A device
/// whose build predates the type logs and skips it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "StudiedPayload")]
#[serde(rename_all = "camelCase")]
pub struct Studied {
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub text_id: Option<String>,
    /// Absent is a text, as every span written before textbooks counted.
    #[serde(default, skip_serializing_if = "StudySource::is_text")]
    #[ts(as = "Option<StudySource>", optional)]
    pub source: StudySource,
    /// Active milliseconds.
    pub ms: f64,
}

/// Legacy, no longer written: folds as a `write` card review graded from its
/// facts (`cardReviewed` carries them now). One character written: the level it was shown at,
/// the strokes missed, whether a hint (or the answer) was shown, and the word
/// it was asked inside. The character's own card and level are folded from
/// these in `(at, event id)` order; nothing about a word reads them. A
/// `character` that is not one Han ideograph, or a level off the ladder, will
/// not parse.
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

/// One graded review of one card (`docs/cards.md`). `durationMs` is from the
/// front shown to the grade, capped at a minute. A `write` card adds the
/// writer's facts, from which its grade was computed; `legacy` marks a review
/// imported from an old export's history, which parameter fitting skips.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(rename = "CardReviewedPayload")]
#[serde(rename_all = "camelCase")]
pub struct CardReviewed {
    pub card: String,
    pub grade: f64,
    pub duration_ms: f64,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub legacy: Option<bool>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub level: Option<u8>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub mistakes: Option<u32>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub hinted: Option<bool>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub item_id: Option<String>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub word: Option<String>,
}

impl CardReviewed {
    pub fn card_id(&self) -> Option<CardId> {
        CardId::parse(&self.card)
    }

    /// A `write` review's facts, all of them, or `None`.
    pub fn written(&self) -> Option<Written> {
        Some(Written {
            level: self.level?,
            mistakes: self.mistakes?,
            hinted: self.hinted?,
        })
    }

    /// A known card, a grade 1–4, a finite duration, and for `write` every
    /// fact with the level on the ladder.
    pub fn is_valid(&self) -> bool {
        let Some(card) = self.card_id() else {
            return false;
        };
        let facts = match card.template {
            Template::Write => {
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

/// One parsed payload; the variant is the event type.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Payload {
    ItemAdded(ItemAdded),
    ItemReviewed(ItemReviewed),
    ReviewAmended(ReviewAmended),
    ItemUpdated(ItemUpdated),
    ItemDeleted(ItemDeleted),
    ChallengeAdded(ChallengeAdded),
    ChallengeServed(ChallengeServed),
    ChallengeReported(ChallengeReported),
    ResultLogged(ChallengeResult),
    ProfileUpdated(Profile),
    TextAdded(TextAdded),
    TextDeleted(TextDeleted),
    WordMarked(WordMarked),
    WordLookedUp(WordLookedUp),
    ConversationStarted(Conversation),
    TurnAdded(ConversationExchange),
    ConversationDeleted(ConversationDeleted),
    ResultOverturned(ResultOverturned),
    Studied(Studied),
    TextRevised(TextRevised),
    TextbookAdded(TextbookAdded),
    TextbookDeleted(TextbookDeleted),
    TextMediaSet(TextMediaSet),
    CharacterPracticed(CharacterPracticed),
    CardReviewed(CardReviewed),
    CardReviewUndone(CardReviewUndone),
    CardStatusSet(CardStatusSet),
    ReviewSettingsSet(ReviewSettings),
}

impl Payload {
    pub fn kind(&self) -> EventType {
        match self {
            Payload::ItemAdded(_) => EventType::ItemAdded,
            Payload::ItemReviewed(_) => EventType::ItemReviewed,
            Payload::ReviewAmended(_) => EventType::ReviewAmended,
            Payload::ItemUpdated(_) => EventType::ItemUpdated,
            Payload::ItemDeleted(_) => EventType::ItemDeleted,
            Payload::ChallengeAdded(_) => EventType::ChallengeAdded,
            Payload::ChallengeServed(_) => EventType::ChallengeServed,
            Payload::ChallengeReported(_) => EventType::ChallengeReported,
            Payload::ResultLogged(_) => EventType::ResultLogged,
            Payload::ProfileUpdated(_) => EventType::ProfileUpdated,
            Payload::TextAdded(_) => EventType::TextAdded,
            Payload::TextDeleted(_) => EventType::TextDeleted,
            Payload::WordMarked(_) => EventType::WordMarked,
            Payload::WordLookedUp(_) => EventType::WordLookedUp,
            Payload::ConversationStarted(_) => EventType::ConversationStarted,
            Payload::TurnAdded(_) => EventType::TurnAdded,
            Payload::ConversationDeleted(_) => EventType::ConversationDeleted,
            Payload::ResultOverturned(_) => EventType::ResultOverturned,
            Payload::Studied(_) => EventType::Studied,
            Payload::TextRevised(_) => EventType::TextRevised,
            Payload::TextbookAdded(_) => EventType::TextbookAdded,
            Payload::TextbookDeleted(_) => EventType::TextbookDeleted,
            Payload::TextMediaSet(_) => EventType::TextMediaSet,
            Payload::CharacterPracticed(_) => EventType::CharacterPracticed,
            Payload::CardReviewed(_) => EventType::CardReviewed,
            Payload::CardReviewUndone(_) => EventType::CardReviewUndone,
            Payload::CardStatusSet(_) => EventType::CardStatusSet,
            Payload::ReviewSettingsSet(_) => EventType::ReviewSettingsSet,
        }
    }

    /// The payload as the log stores it.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("payloads serialise")
    }
}

/// Parses one payload against the schema its type names — `payloadSchemas[type].safeParse`.
pub fn parse_payload(kind: EventType, raw: &Value) -> Option<Payload> {
    fn typed<T: for<'de> Deserialize<'de>>(raw: &Value, wrap: fn(T) -> Payload) -> Option<Payload> {
        serde_json::from_value::<T>(raw.clone()).ok().map(wrap)
    }
    match kind {
        EventType::ItemAdded => typed(raw, Payload::ItemAdded),
        EventType::ItemReviewed => typed(raw, Payload::ItemReviewed),
        EventType::ReviewAmended => typed(raw, Payload::ReviewAmended),
        EventType::ItemUpdated => typed(raw, Payload::ItemUpdated),
        EventType::ItemDeleted => typed(raw, Payload::ItemDeleted),
        EventType::ChallengeAdded => typed(raw, Payload::ChallengeAdded),
        EventType::ChallengeServed => typed(raw, Payload::ChallengeServed),
        EventType::ChallengeReported => typed(raw, Payload::ChallengeReported),
        EventType::ResultLogged => typed(raw, Payload::ResultLogged),
        EventType::ProfileUpdated => typed(raw, Payload::ProfileUpdated),
        // Both bodies, or neither, is a payload that will not parse.
        EventType::TextAdded => serde_json::from_value::<TextAdded>(raw.clone())
            .ok()
            .filter(TextAdded::is_valid)
            .map(Payload::TextAdded),
        EventType::TextDeleted => typed(raw, Payload::TextDeleted),
        EventType::WordMarked => typed(raw, Payload::WordMarked),
        EventType::WordLookedUp => typed(raw, Payload::WordLookedUp),
        EventType::ConversationStarted => typed(raw, Payload::ConversationStarted),
        EventType::TurnAdded => typed(raw, Payload::TurnAdded),
        EventType::ConversationDeleted => typed(raw, Payload::ConversationDeleted),
        EventType::ResultOverturned => typed(raw, Payload::ResultOverturned),
        EventType::Studied => typed(raw, Payload::Studied),
        EventType::TextRevised => serde_json::from_value::<TextRevised>(raw.clone())
            .ok()
            .filter(|p| is_object_hash(&p.content))
            .map(Payload::TextRevised),
        // A book is always by reference, and the reference must be a name.
        EventType::TextbookAdded => serde_json::from_value::<TextbookAdded>(raw.clone())
            .ok()
            .filter(|p| is_object_hash(&p.content))
            .map(Payload::TextbookAdded),
        EventType::TextbookDeleted => typed(raw, Payload::TextbookDeleted),
        EventType::TextMediaSet => serde_json::from_value::<TextMediaSet>(raw.clone())
            .ok()
            .filter(|p| valid_media(&p.media))
            .map(Payload::TextMediaSet),
        EventType::CharacterPracticed => serde_json::from_value::<CharacterPracticed>(raw.clone())
            .ok()
            .filter(CharacterPracticed::is_valid)
            .map(Payload::CharacterPracticed),
        EventType::CardReviewed => serde_json::from_value::<CardReviewed>(raw.clone())
            .ok()
            .filter(CardReviewed::is_valid)
            .map(Payload::CardReviewed),
        EventType::CardReviewUndone => typed(raw, Payload::CardReviewUndone),
        EventType::CardStatusSet => serde_json::from_value::<CardStatusSet>(raw.clone())
            .ok()
            .filter(|p| CardId::parse(&p.card).is_some())
            .map(Payload::CardStatusSet),
        EventType::ReviewSettingsSet => serde_json::from_value::<ReviewSettings>(raw.clone())
            .ok()
            .filter(ReviewSettings::is_valid)
            .map(Payload::ReviewSettingsSet),
    }
}

/* -------------------------------------------------------------------------- */
/* Envelope                                                                    */
/* -------------------------------------------------------------------------- */

/// One row as the log holds it and as push and export ship it: the envelope
/// read, the payload untouched.
///
/// Neither sync nor export may require that *this* build understands a row. A
/// kind a newer build writes, or a payload whose schema has since widened, has
/// to survive a round trip through an older device rather than be dropped on
/// the floor — so `type` is a plain string here, not an `EventType`, and
/// `payload` is opaque. Only `typed_event`, and the merge rules behind it, ever
/// interpret one.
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

/// One event this build understands: a known type and a payload its schema
/// accepts, ready for a merge rule.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SyncEvent {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: EventType,
    pub at: f64,
    pub device: String,
    /// The language library this fact belongs to. Legacy events all belong to
    /// the reserved singleton library.
    #[serde(skip)]
    pub profile_id: String,
    pub payload: Payload,
}

/// Wire wrapper for profile-scoped facts. Keeping the scope inside a new event
/// kind means an older client preserves the row but does not accidentally
/// materialise it into its one legacy library.
pub const SCOPED_EVENT_TYPE: &str = "profileEvent";

/// The profile an unscoped event belongs to: every event from before profiles
/// existed, and the key the `profile` table's one legacy row is stored under.
pub const PROFILE_ID: &str = "singleton";

/// Reads one row off the wire or out of an export file as far as the envelope,
/// and no further.
///
/// `None` only for something that is not an envelope at all — no `id`, a type
/// that is not a string, an `at` that is not a number. The payload is carried
/// exactly as it arrived, because a row this build cannot type is still a row
/// the log has to keep and push.
pub fn parse_envelope(raw: &Value) -> Option<RawEvent> {
    let outer = raw.as_object()?;
    Some(RawEvent {
        id: outer.get("id")?.as_str()?.to_owned(),
        kind: outer.get("type")?.as_str()?.to_owned(),
        at: outer.get("at")?.as_f64()?,
        device: outer.get("device")?.as_str()?.to_owned(),
        // `z.unknown()` lets the key be absent; what stands in for it is `null`,
        // which no payload schema accepts.
        payload: outer.get("payload").cloned().unwrap_or(Value::Null),
    })
}

/// The typed event a merge rule can be applied from, or `None` for a row whose
/// type or payload shape this build does not know — which is a row to skip,
/// never one to drop from the log.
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

/// Validates one event off the wire or out of an export file: the envelope and
/// the schema its type names, in one step.
///
/// `None` for anything else — the caller skips the *rule*, not the row.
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

    /// One raw payload per type with **every** optional field present: the
    /// `parseEvent(raw) == raw` test, which is what catches a struct that forgot
    /// a field. Add a field to a type, add it here, or this is the test that fails.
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

    /// `value` with every whole-valued number as an integer. serde_json keeps
    /// `1` and `1.0` apart and an `f64` field writes the second; the round trip
    /// is about fields and values, not about how a number prints.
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
