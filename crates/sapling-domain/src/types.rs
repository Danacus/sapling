//! The domain types persistence carries — the source of the wire types
//! `src/lib/types.ts` re-exports.
//!
//! Every struct derives both directions: the same shape is a `Backend`
//! argument on the way in and a read result on the way out, and several are
//! event payloads verbatim (`Profile` is `profileUpdated`, `Conversation` is
//! `conversationStarted`,
//! `ConversationExchange` is `turnAdded`, `ChallengeResult` is `resultLogged`).
//! Each also derives `TS`: `pnpm core:types` writes its TypeScript declaration,
//! doc comments included, into `src/lib/db/generated/` at build time.
//!
//! Optional fields follow zod's `.optional()` exactly: absent is fine, `null`
//! is a parse error, and an absent field is *omitted* when written back rather
//! than serialised as `null` — which is what `JSON.stringify` does with
//! `undefined`, and what keeps `parseEvent(raw)` equal to `raw`. Each carries
//! `#[ts(optional)]` beside its serde attributes, so TypeScript reads it as
//! `field?: T`, never `T | null`.

use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

use crate::cards::WordCards;

/// zod's `.optional()`: missing is `None`, present must parse, `null` does not.
///
/// Pair with `#[serde(default)]` so a missing key becomes `None` without ever
/// reaching this function — serde's own `Option` would also accept `null`.
pub fn absent_or<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

/* -------------------------------------------------------------------------- */
/* Enumerations — zod `z.enum`/`z.literal`, so an unknown string is a parse error */
/* -------------------------------------------------------------------------- */

/// CEFR-ish proficiency buckets a prompt is pitched at. Derived from the size
/// of the learner's library (`sapling-llm`'s `level_for`), never asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Beginner,
    Elementary,
    Intermediate,
    Advanced,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Beginner => "beginner",
            Level::Elementary => "elementary",
            Level::Intermediate => "intermediate",
            Level::Advanced => "advanced",
        }
    }
}

/// What a knowledge item is: a word or phrase, or a grammar point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Vocab,
    Grammar,
}

impl ItemKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ItemKind::Vocab => "vocab",
            ItemKind::Grammar => "grammar",
        }
    }
}

/// Grading outcome for a single answered challenge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Correct,
    Almost,
    Wrong,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::Correct => "correct",
            Verdict::Almost => "almost",
            Verdict::Wrong => "wrong",
        }
    }
}

/// Where a reading text came from: written by the model from the vocabulary,
/// or imported by the learner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum TextSource {
    Generated,
    Imported,
}

impl TextSource {
    pub fn as_str(self) -> &'static str {
        match self {
            TextSource::Generated => "generated",
            TextSource::Imported => "imported",
        }
    }
}

/// Who opens a conversation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Speaker {
    Teacher,
    Learner,
}

/// `z.literal('learner')`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum LearnerRole {
    Learner,
}

/// `z.literal('teacher')`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum TeacherRole {
    Teacher,
}

/* -------------------------------------------------------------------------- */
/* Profile                                                                     */
/* -------------------------------------------------------------------------- */

/// The learner's configuration, captured during onboarding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    /// Language the learner already speaks, e.g. `'nl'` or `'English'`.
    pub native_language: String,
    /// Language being learned, by name: what every prompt reads.
    pub target_language: String,
    /// The canonical BCP-47 tag the picker chose for `native_language`.
    /// Absent on profiles typed as free text before the picker existed.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub native_language_tag: Option<String>,
    /// The tag for `target_language`; voice, dictation and romanization route
    /// on it, and with none they do nothing language-specific.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub target_language_tag: Option<String>,
    /// **Deprecated: never read.** The learner used to pick a level; every
    /// prompt now reads it off the library instead (`sapling-llm`'s
    /// `level_for`). Still required here because an older build on another
    /// synced device needs it to parse a profile, so a new profile is written
    /// `beginner` and an edited one keeps whatever it had.
    pub level: Level,
    /// **Deprecated: never read.** Topics the learner once picked; `about`
    /// personalises better and is all a prompt carries now. Kept, like
    /// `level`, for older builds only: a new profile writes `[]` and an edit
    /// keeps the stored list.
    pub interests: Vec<String>,
    /// The learner describing themselves in their own words — job, city,
    /// family, tastes, whatever they care to say. Written on the profile page
    /// and sent (capped, see `MAX_ABOUT_CHARS` in `$lib/llm`) with every
    /// generation request, so scenarios can be set in their actual life
    /// instead of a generic one. Never required: absent or blank simply
    /// personalizes nothing.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub about: Option<String>,
    /// OpenRouter model id, e.g. `'openai/gpt-4o-mini'`.
    pub model: String,
    /// Epoch milliseconds.
    pub created_at: f64,
    /// The success rate challenges are pitched at. Absent on every profile
    /// written before it existed, which reads as `normal`; a change takes
    /// effect on the next pick and rebuilds nothing.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub aim: Option<Aim>,
}

/// How hard the learner wants their challenges: the chance of a right answer
/// serving aims at (`sapling-challenges`' `data/model.json`: easier, normal
/// and harder are 90%, 80% and 70%).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Aim {
    Easier,
    #[default]
    Normal,
    Harder,
}

impl Aim {
    pub fn as_str(self) -> &'static str {
        match self {
            Aim::Easier => "easier",
            Aim::Normal => "normal",
            Aim::Harder => "harder",
        }
    }
}

/* -------------------------------------------------------------------------- */
/* Knowledge items                                                             */
/* -------------------------------------------------------------------------- */

/// One review in a v1/v2 export file's item `history`, which imports as a
/// legacy `read` review. `grade` is the FSRS rating, 1–4.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct HistoryEntry {
    pub at: f64,
    pub grade: f64,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub device: Option<String>,
}

/// One learnable atom (a word, phrase or grammar point) tracked by the SRS.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeItem {
    pub id: String,
    pub kind: ItemKind,
    /// The item as it appears in the target language.
    pub term: String,
    /// The meaning in the learner's native language.
    pub meaning: String,
    /// Latin-script reading of `term`, for target languages that are not
    /// written in the Latin script (pinyin, romaji, revised romanization, ...).
    /// Absent for Latin-script languages.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub romanization: Option<String>,
    /// Optional usage notes, gender, conjugation hints, etc.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub notes: Option<String>,
    /// Epoch milliseconds.
    pub introduced_at: f64,
    /// The word's cards, derived by the core as of the read (`docs/cards.md`).
    /// Every read that hands out a word attaches them; an item built by hand
    /// (an argument to `upsertItems`) has none.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub cards: Option<WordCards>,
}

/* -------------------------------------------------------------------------- */
/* Results                                                                     */
/* -------------------------------------------------------------------------- */

/// The learner's answer to a single challenge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ChallengeResult {
    pub challenge_id: String,
    pub verdict: Verdict,
    /// Raw input, kept for review screens and analytics.
    pub answer_given: String,
    /// Epoch milliseconds.
    pub at: f64,
    /// The help level the challenge was shown at — `sapling-challenges`' `help.rs`
    /// names them (`pick-6`, `typed-hidden`, `listening`). What the difficulty
    /// model learns from; absent on an answer logged before it was recorded,
    /// which replay reconstructs instead.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub shown: Option<String>,
}

/// Everything the learner did on one local calendar day, read straight off
/// the base tables — there is no aggregate to keep in step. `count` keeps its
/// old name: it is the answers given in drills, and the home screen's strip
/// reads it. The rest is what a day looks like beyond the drill: how those
/// answers went, how many distinct words were reviewed by any route, how many
/// were looked up while reading, and how many joined the garden.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct DailyActivity {
    pub day: String,
    pub count: f64,
    pub correct: f64,
    pub almost: f64,
    pub wrong: f64,
    pub reviewed: f64,
    pub lookups: f64,
    pub added: f64,
}

/// The deck at the end of one local day, replayed from each card's reviews:
/// `due` is the review backlog, `cards` every card reviewed at least once by
/// then, `mature` those whose stability had reached the mature line. A day no
/// count moved on is absent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct DeckDay {
    pub day: String,
    pub due: f64,
    pub cards: f64,
    pub mature: f64,
}

/// Where a `studied` span was spent: on a stored text, or in the textbook page
/// viewer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum StudySource {
    #[default]
    Text,
    Textbook,
}

impl StudySource {
    pub fn is_text(&self) -> bool {
        *self == StudySource::Text
    }

    pub fn as_str(self) -> &'static str {
        match self {
            StudySource::Text => "text",
            StudySource::Textbook => "textbook",
        }
    }
}

/// What kind of study a session was: taking the language in (reading a text,
/// following its recording), putting it out (a conversation), practice
/// (answering challenges), reading a textbook in the page viewer, adding
/// words to the vocabulary, or writing characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum StudyMode {
    Input,
    Output,
    Practice,
    Textbook,
    Words,
    Writing,
    Review,
}

impl StudyMode {
    pub fn as_str(self) -> &'static str {
        match self {
            StudyMode::Input => "input",
            StudyMode::Output => "output",
            StudyMode::Practice => "practice",
            StudyMode::Textbook => "textbook",
            StudyMode::Words => "words",
            StudyMode::Writing => "writing",
            StudyMode::Review => "review",
        }
    }
}

/// One mode's study in one whole local hour, read straight off the base
/// tables — the neutral shape a study-time leaderboard is fed from.
///
/// `id` is `"{mode}-{hour start, epoch ms}"`, so every synced device folds the
/// same log into the same ids and a receiver that upserts by id never counts
/// an hour twice. The numbers are totals for the hour, not deltas: a span that
/// arrives late from another device changes the total in place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct StudySession {
    pub id: String,
    /// The earliest activity inside the hour.
    pub at: f64,
    pub mode: StudyMode,
    /// Active minutes in the hour, to 0.1 — `0` for practice, words and
    /// writing, which are counted instead; `review` is counted and has its
    /// reviews' durations too.
    pub minutes: f64,
    /// Challenges answered in the hour — practice only, `0` otherwise.
    pub answers: f64,
    /// Words added in the hour — `words` mode only, `0` otherwise.
    pub words: f64,
    /// Characters practised in the hour — `writing` mode only, `0` otherwise.
    pub characters: f64,
    /// Word cards reviewed in the hour — `review` mode only, `0` otherwise.
    /// The same hour's `minutes` are those reviews' durations.
    pub reviews: f64,
}

/* -------------------------------------------------------------------------- */
/* Reading                                                                     */
/* -------------------------------------------------------------------------- */

/// One unit of a `ReadingText`, as its source cut it: a subtitle cue, or a
/// paragraph of prose.
///
/// Stored as the source had it and never re-cut: a cue keeps the span it was
/// shown for, and sentences exist only on screen, where the reader splits a
/// segment too long for one page (`$lib/reading`'s `paginate`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Segment {
    /// The segment in the target language, verbatim apart from trimming.
    pub text: String,
    /// When this segment is spoken, in milliseconds from the start of the
    /// media it was imported from — present only for a text imported as
    /// subtitles. Offsets into a recording, not epoch times. Both or neither
    /// with `end`.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub start: Option<f64>,
    /// End of `start`'s span, same units and the same all-or-nothing rule.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub end: Option<f64>,
}

/// What a text's segment timings are timings *into*: the recording the
/// learner imported the subtitles from.
///
/// A reference, never the media itself — nothing about a video is small enough
/// or ours enough to put in a log that syncs to every paired device. A `file`
/// keeps only the name, enough to ask "is this the one?" when the text is
/// opened again; a `youtube` keeps the id, which is the whole address.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ReadingMedia {
    Youtube {
        #[serde(rename = "videoId")]
        video_id: String,
    },
    File {
        /// The file's name as the learner's disk spells it, for the "choose it
        /// again" prompt.
        name: String,
        /// Its MIME type when the browser offered one — a hint for the picker.
        #[serde(
            rename = "type",
            default,
            deserialize_with = "absent_or",
            skip_serializing_if = "Option::is_none"
        )]
        #[ts(optional)]
        mime: Option<String>,
    },
}

/// At most one recording of each kind.
pub fn valid_media(media: &[ReadingMedia]) -> bool {
    let count = |youtube: bool| {
        media
            .iter()
            .filter(|m| matches!(m, ReadingMedia::Youtube { .. }) == youtube)
            .count()
    };
    count(true) <= 1 && count(false) <= 1
}

/// A list, or one bare element read as a list of one.
fn one_or_many<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany<T> {
        Many(Vec<T>),
        One(T),
    }
    Ok(match OneOrMany::deserialize(deserializer)? {
        OneOrMany::Many(items) => items,
        OneOrMany::One(item) => vec![item],
    })
}

/// A text the learner reads (or listens to) for comprehension — written by the
/// model from their vocabulary, or imported from a paste, a file or a video's
/// subtitles.
///
/// Only the text: no readings, no translations, no glossary. Everything the
/// reader shows about a word (its status, its reading, whether it is
/// highlighted) is derived at render time from the vocabulary and the
/// learner's marks.
///
/// This is what `addText` takes and every read returns, `segments` always
/// resolved — not the `textAdded` payload, which carries the body inline or
/// names an immutable object (`events.rs`' `TextAdded`), and whose body a
/// `textRevised` may since have replaced. A read returns the current one.
///
/// A `textAdded` written before segments were the stored unit carries
/// `sentences` with a `reading`, a `translation` and a `glossary` beside them;
/// `sentences` reads as `segments` and the rest is dropped on the way in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReadingText {
    pub id: String,
    /// Short, in the target language.
    pub title: String,
    pub source: TextSource,
    /// The learner's topic, when a generated text was asked for one.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub topic: Option<String>,
    /// The text as its source cut it — one per cue, or one per paragraph.
    #[serde(alias = "sentences")]
    pub segments: Vec<Segment>,
    /// The recordings the segment timings belong to: at most one `youtube` and
    /// one `file` ([`valid_media`]), the same recording both. Set at import and
    /// replaced whole by `textMediaSet`. Absent is none; a single object (the
    /// shape before a text could hold two) reads as a list of one.
    #[serde(
        default,
        deserialize_with = "one_or_many",
        skip_serializing_if = "Vec::is_empty"
    )]
    #[ts(as = "Option<Vec<ReadingMedia>>", optional)]
    pub media: Vec<ReadingMedia>,
    /// Epoch milliseconds.
    pub created_at: f64,
}

/* -------------------------------------------------------------------------- */
/* Conversations                                                               */
/* -------------------------------------------------------------------------- */

/// One line of the target language with its Latin reading. `$lib/conversation`'s
/// `TargetLine` has the same shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ConversationLine {
    pub text: String,
    /// Absent for targets already written in the Latin script.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub reading: Option<String>,
}

/// Whether a goal-driven scene has reached its resolution on a teacher turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ConversationOutcome {
    Achieved,
    Failed,
}

/// The scene both sides play, fixed for a conversation's whole life.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ConversationScenario {
    /// Native language: the setup has to be understood before the target
    /// language starts.
    pub setting: String,
    pub teacher_role: String,
    pub learner_role: String,
    /// Native language: the concrete thing the learner is trying to accomplish.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub goal: Option<String>,
    /// Native language: the obstacle or hidden constraint the teacher plays.
    /// Kept out of the learner's view while the scene is in play.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub complication: Option<String>,
    pub first_speaker: Speaker,
    /// The teacher's opening line — present exactly when it speaks first.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub opener: Option<ConversationLine>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub opener_translation: Option<String>,
}

/// The learner's whole message rewritten, with an optional note.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ConversationCorrection {
    pub corrected: ConversationLine,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub note: Option<String>,
}

/// One tool the teacher ran on a turn — `add_words`, in practice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ConversationAction {
    pub tool: String,
    pub summary: String,
    pub ok: bool,
}

/// What the learner wrote, with what came back *about* it.
///
/// `heard` and `correction` arrive with the *next* teacher turn and belong to
/// this bubble, so they are stored on it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ConversationLearnerTurn {
    pub role: LearnerRole,
    /// Exactly what they typed, never the corrected version.
    pub text: String,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub heard: Option<ConversationLine>,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub correction: Option<ConversationCorrection>,
}

/// One teacher line, with whatever it filed away while writing it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ConversationTeacherTurn {
    pub role: TeacherRole,
    pub reply: ConversationLine,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub translation: Option<String>,
    pub actions: Vec<ConversationAction>,
    /// Present on the turn where the scene's goal resolves (won or lost).
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub outcome: Option<ConversationOutcome>,
    /// Short native-language note summarizing how the scene ended.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub outcome_note: Option<String>,
}

/// A role-played conversation, as the library lists it. The scene is
/// immutable; only the transcript grows, one `ConversationExchange` at a time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub scenario: ConversationScenario,
    /// What the learner asked to talk about, when they asked for anything.
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub topic: Option<String>,
    /// Epoch milliseconds.
    pub created_at: f64,
}

/// The unit of persistence: one learner message and the teacher turn that
/// answered it, stored together because that is the only state the turn loop
/// can resume from. `learner` is absent only at index 0, where the scenario's
/// opener seeds the transcript.
///
/// Identity is `(conversationId, index)`, derived from the content and so the
/// same on every device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ConversationExchange {
    pub conversation_id: String,
    /// Position in the transcript, from 0.
    pub index: f64,
    #[serde(
        default,
        deserialize_with = "absent_or",
        skip_serializing_if = "Option::is_none"
    )]
    #[ts(optional)]
    pub learner: Option<ConversationLearnerTurn>,
    pub teacher: ConversationTeacherTurn,
}

/// One library row: the conversation plus the two facts a shelf entry needs of
/// its transcript, counted in SQL rather than by loading every transcript.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSummary {
    #[serde(flatten)]
    pub conversation: Conversation,
    /// How many exchanges are stored, opener included.
    pub turn_count: f64,
    /// When the last one landed; absent while the transcript is still empty.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub last_turn_at: Option<f64>,
    /// Latest goal resolution across the transcript, when the scene has ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub outcome: Option<ConversationOutcome>,
}

/// `getConversation`'s answer: the scene and its whole transcript in `index`
/// order.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ConversationDetail {
    pub conversation: Conversation,
    pub exchanges: Vec<ConversationExchange>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    #[test]
    fn optional_rejects_null_and_omits_absent() {
        let ok: Segment = serde_json::from_value(json!({ "text": "a" })).unwrap();
        assert_eq!(ok.start, None);
        assert_eq!(serde_json::to_value(&ok).unwrap(), json!({ "text": "a" }));

        let null = serde_json::from_value::<Segment>(json!({ "text": "a", "start": null }));
        assert!(null.is_err(), "zod's .optional() does not accept null");
    }

    #[test]
    fn unknown_fields_are_stripped() {
        let segment: Segment = serde_json::from_value(json!({ "text": "t", "extra": 1 })).unwrap();
        assert_eq!(
            serde_json::to_value(&segment).unwrap(),
            json!({ "text": "t" })
        );
    }

    #[test]
    fn an_old_text_reads_as_segments_and_loses_its_annotations() {
        let text: ReadingText = serde_json::from_value(json!({
            "id": "t", "title": "T", "source": "imported",
            "sentences": [
                { "text": "Hola.", "reading": "r", "translation": "Hi.", "start": 0, "end": 1200 },
                { "text": "Adiós.", "translation": "Bye." }
            ],
            "glossary": [{ "term": "hola", "meaning": "hi" }],
            "createdAt": 9
        }))
        .unwrap();
        assert_eq!(
            serde_json::to_value(&text).unwrap(),
            json!({
                "id": "t", "title": "T", "source": "imported",
                "segments": [{ "text": "Hola.", "start": 0.0, "end": 1200.0 }, { "text": "Adiós." }],
                "createdAt": 9.0
            })
        );
    }

    #[test]
    fn media_is_a_tagged_union() {
        let file: ReadingMedia =
            serde_json::from_value(json!({ "kind": "file", "name": "a.mp4", "type": "video/mp4" }))
                .unwrap();
        assert_eq!(
            serde_json::to_value(&file).unwrap(),
            json!({ "kind": "file", "name": "a.mp4", "type": "video/mp4" })
        );
        assert!(serde_json::from_value::<ReadingMedia>(json!({ "kind": "tape" })).is_err());
    }

    #[test]
    fn a_text_reads_one_recording_or_a_list() {
        let read = |media: Value| {
            serde_json::from_value::<ReadingText>(json!({
                "id": "t", "title": "T", "source": "imported", "segments": [],
                "media": media, "createdAt": 1
            }))
            .map(|text| text.media)
        };
        let youtube = ReadingMedia::Youtube {
            video_id: "v".into(),
        };
        assert_eq!(
            read(json!({ "kind": "youtube", "videoId": "v" })).unwrap(),
            vec![youtube.clone()]
        );
        assert_eq!(
            read(
                json!([{ "kind": "youtube", "videoId": "v" }, { "kind": "file", "name": "a.mp4" }])
            )
            .unwrap()
            .len(),
            2
        );
        assert!(read(json!(null)).is_err());
        assert!(valid_media(std::slice::from_ref(&youtube)));
        assert!(!valid_media(&[youtube.clone(), youtube]));
    }
}
