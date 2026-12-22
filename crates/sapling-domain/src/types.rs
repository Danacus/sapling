//! The domain types persistence carries, and the source of the TypeScript ones.
//!
//! An optional field is absent or present, never `null`, and is omitted when
//! absent: `absent_or` and `skip_serializing_if`, with `#[ts(optional)]` beside
//! them.

use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

use crate::cards::WordCards;

/// A missing field is `None`, `null` is a parse error. Pair with
/// `#[serde(default)]`; serde's own `Option` would accept `null`.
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

names!(Level {
    Beginner => "beginner",
    Elementary => "elementary",
    Intermediate => "intermediate",
    Advanced => "advanced",
});

/// What a knowledge item is: a word or phrase, or a grammar point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ItemKind {
    Vocab,
    Grammar,
}

names!(ItemKind { Vocab => "vocab", Grammar => "grammar" });

/// Grading outcome for a single answered challenge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Correct,
    Almost,
    Wrong,
}

names!(Verdict { Correct => "correct", Almost => "almost", Wrong => "wrong" });

/// Where a reading text came from: written by the model from the vocabulary,
/// or imported by the learner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum TextSource {
    Generated,
    Imported,
}

names!(TextSource { Generated => "generated", Imported => "imported" });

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
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub native_language_tag: Option<String>,
    /// The tag for `target_language`; voice, dictation and romanization route
    /// on it, and with none they do nothing language-specific.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub target_language_tag: Option<String>,
    /// Deprecated, never read: older builds need it to parse a profile, so a
    /// new one writes `beginner` and an edit keeps what it had.
    pub level: Level,
    /// Deprecated, never read: kept for older builds. A new profile writes `[]`
    /// and an edit keeps the stored list.
    pub interests: Vec<String>,
    /// The learner in their own words, sent (capped) with every generation
    /// request.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub about: Option<String>,
    /// OpenRouter model id, e.g. `'openai/gpt-4o-mini'`.
    pub model: String,
    /// Epoch milliseconds.
    pub created_at: f64,
    /// The success rate challenges are pitched at; absent reads as `normal`.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub aim: Option<Aim>,
}

impl Profile {
    /// Whether there are characters to write: by tag, or by name on a profile
    /// from before the language picker.
    pub fn learns_chinese(&self) -> bool {
        let named = |language: &str| {
            let language = language.trim().to_lowercase();
            matches!(language.split('-').next(), Some("zh" | "cmn"))
                || ["chinese", "mandarin", "putonghua", "中文", "普通话"]
                    .iter()
                    .any(|name| language.contains(name))
        };
        named(
            self.target_language_tag
                .as_deref()
                .unwrap_or(&self.target_language),
        )
    }
}

/// What every prompt knows about the learner. The level a prompt is pitched at
/// is read off the library, never off the profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LearnerProfile {
    pub native_language: String,
    pub target_language: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub about: Option<String>,
}

impl From<&Profile> for LearnerProfile {
    fn from(profile: &Profile) -> LearnerProfile {
        let about = profile.about.as_deref().map(str::trim);
        LearnerProfile {
            native_language: profile.native_language.clone(),
            target_language: profile.target_language.clone(),
            about: about.filter(|a| !a.is_empty()).map(str::to_owned),
        }
    }
}

/// The chance of a right answer serving aims at: easier, normal and harder are
/// 90%, 80% and 70%.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Aim {
    Easier,
    #[default]
    Normal,
    Harder,
}

names!(Aim { Easier => "easier", Normal => "normal", Harder => "harder" });

/* -------------------------------------------------------------------------- */
/* Knowledge items                                                             */
/* -------------------------------------------------------------------------- */

/// One review in a v1/v2 export file's item `history`, which imports as a
/// legacy `read` review. `grade` is the FSRS rating, 1–4.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct HistoryEntry {
    pub at: f64,
    pub grade: f64,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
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
    /// Reading of `term` for a language not written in the Latin script.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub romanization: Option<String>,
    /// Optional usage notes, gender, conjugation hints, etc.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub notes: Option<String>,
    /// Epoch milliseconds.
    pub introduced_at: f64,
    /// The word's cards as of the read. Every read attaches them; an item built
    /// by hand has none.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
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
    /// The help level the challenge was shown at (`help.rs`). Absent on an old
    /// answer, for which replay reconstructs it.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub shown: Option<String>,
}

/// What the learner did on one local calendar day.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
pub struct DailyActivity {
    pub day: String,
    /// Challenges answered; the next three split them.
    pub answers: f64,
    pub correct: f64,
    pub almost: f64,
    pub wrong: f64,
    /// Card reviews.
    pub reviewed: f64,
    pub lookups: f64,
    /// Words added to the garden.
    pub added: f64,
}

/// The deck at the end of one local day: cards due, reviewed at least once, and
/// stable enough to be mature.
#[derive(Debug, Clone, PartialEq)]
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
}

names!(StudySource { Text => "text", Textbook => "textbook" });

/// What kind of study a session was: `input` is reading or following a
/// recording, `output` a conversation, `textbook` the page viewer.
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

names!(StudyMode {
    Input => "input",
    Output => "output",
    Practice => "practice",
    Textbook => "textbook",
    Words => "words",
    Writing => "writing",
    Review => "review",
});

/// One mode's study in one local hour.
///
/// `id` is `"{mode}-{hour start, epoch ms}"` and the numbers are totals, so a
/// receiver that upserts by id never counts an hour twice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct StudySession {
    pub id: String,
    /// The earliest activity inside the hour.
    pub at: f64,
    pub mode: StudyMode,
    /// Active minutes in the hour, to 0.1; `0` for the modes that are counted
    /// instead.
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

/// One unit of a `ReadingText`, exactly as its source cut it: a subtitle cue,
/// or a paragraph of prose.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct Segment {
    /// The segment in the target language, verbatim apart from trimming.
    pub text: String,
    /// When this segment is spoken, in milliseconds into the recording. Both or
    /// neither with `end`.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub start: Option<f64>,
    /// End of `start`'s span, same units and the same all-or-nothing rule.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub end: Option<f64>,
}

/// The recording a text's timings are into. A reference, never the media: a
/// file keeps only its name.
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

/// A text the learner reads or listens to: written by the model, or imported.
///
/// This is what `addText` takes and every read returns, with `segments`
/// resolved. The `textAdded` payload names its body as an immutable object
/// (`events.rs`).
///
/// A `textAdded` written before a text was only its text carried more; the rest
/// is dropped on the way in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReadingText {
    pub id: String,
    /// Short, in the target language.
    pub title: String,
    pub source: TextSource,
    /// The learner's topic, when a generated text was asked for one.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub topic: Option<String>,
    /// The text as its source cut it — one per cue, or one per paragraph.
    #[serde(alias = "sentences")]
    pub segments: Vec<Segment>,
    /// At most one `youtube` and one `file`, the same recording both. A single
    /// object, the older shape, reads as a list of one.
    #[serde(default, deserialize_with = "one_or_many", skip_serializing_if = "Vec::is_empty")]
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
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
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

names!(ConversationOutcome { Achieved => "achieved", Failed => "failed" });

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
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub goal: Option<String>,
    /// Native language: the obstacle or hidden constraint the teacher plays.
    /// Kept out of the learner's view while the scene is in play.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub complication: Option<String>,
    pub first_speaker: Speaker,
    /// The teacher's opening line — present exactly when it speaks first.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub opener: Option<ConversationLine>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub opener_translation: Option<String>,
}

/// The learner's whole message rewritten, with an optional note.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ConversationCorrection {
    pub corrected: ConversationLine,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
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

/// What the learner wrote, with what came back about it: `heard` and
/// `correction` arrive with the next teacher turn and are stored here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct ConversationLearnerTurn {
    pub role: LearnerRole,
    /// Exactly what they typed, never the corrected version.
    pub text: String,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub heard: Option<ConversationLine>,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub correction: Option<ConversationCorrection>,
}

/// One teacher line, with whatever it filed away while writing it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ConversationTeacherTurn {
    pub role: TeacherRole,
    pub reply: ConversationLine,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub translation: Option<String>,
    pub actions: Vec<ConversationAction>,
    /// Present on the turn where the scene's goal resolves (won or lost).
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub outcome: Option<ConversationOutcome>,
    /// Short native-language note summarizing how the scene ended.
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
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
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub topic: Option<String>,
    /// Epoch milliseconds.
    pub created_at: f64,
}

/// The unit of persistence: one learner message and the teacher turn that
/// answered it. `learner` is absent only at index 0, the scenario's opener. Its
/// identity is `(conversationId, index)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ConversationExchange {
    pub conversation_id: String,
    /// Position in the transcript, from 0.
    pub index: f64,
    #[serde(default, deserialize_with = "absent_or", skip_serializing_if = "Option::is_none")]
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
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
