//! The core's calls by name: `(method, args)` in, one JSON answer out.
//! `backend!` is the method table; it expands into [`dispatch`] and the
//! TypeScript `Backend` interface. `None` is `undefined`, arguments after a `;`
//! are optional, and `as "..."` names the TypeScript type of opaque JSON.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde_json::Value;

use sapling_challenges::brief::{Dispute, Learner, ReadingStyle, RefillPlan, TextBrief};
use sapling_challenges::vocabulary::{NewWord, WordsAdded};
use sapling_challenges::{Challenge, ChallengeAnswer, Graded};
use sapling_db::cards::{DeckSummary, ReviewFiled, ReviewQueue};
use sapling_db::practice::{PracticeConditions, PracticeDevice, PracticeStep, PracticeSummary};
use sapling_db::profiles::LanguageProfile;
use sapling_db::screens::{Activity, Home};
use sapling_db::writing::{WritingCard, WritingPractice};
use sapling_db::{Clip, Core, Error, Result};
use sapling_domain::cards::{CardStatus, ReviewSettings};
use sapling_domain::events::{parse_payload, EventType, Payload, RawEvent};
use sapling_domain::objects::ContentObject;
use sapling_domain::types::{
    ConversationDetail, ConversationExchange, ConversationLearnerTurn, ConversationScenario,
    ConversationSummary, ConversationTeacherTurn, KnowledgeItem, Profile, ReadingMedia,
    ReadingText, Segment, StudySession,
};
use sapling_import::{ImportedSource, MergedTranscript, TranscriptInput};

/// The `i`th argument, `null` when the caller passed fewer.
fn arg(args: &[Value], i: usize) -> &Value {
    args.get(i).unwrap_or(&Value::Null)
}

/// A required argument, parsed as `T`.
fn required<T: DeserializeOwned>(method: &str, args: &[Value], i: usize) -> Result<T> {
    let value = arg(args, i);
    if value.is_null() {
        return Err(Error(format!("{method}: argument {i} is missing")));
    }
    serde_json::from_value(value.clone()).map_err(|e| Error(format!("{method}: argument {i}: {e}")))
}

/// An optional argument: `None` when absent, otherwise parsed as `T`.
fn optional<T: DeserializeOwned>(method: &str, args: &[Value], i: usize) -> Result<Option<T>> {
    if arg(args, i).is_null() {
        Ok(None)
    } else {
        required(method, args, i).map(Some)
    }
}

/// The argument array off the wire.
fn arguments(method: &str, json: &str) -> std::result::Result<Vec<Value>, String> {
    serde_json::from_str(json).map_err(|e| format!("{method}: arguments are not a JSON array: {e}"))
}

/// A table of the window's own calls, one argument object each: the dispatch,
/// and under test the same metadata `backend!` gives. `[async]` awaits.
macro_rules! calls {
    (
        [$($asyncness:tt)?] $name:literal $dispatch:ident $methods:ident $visit:ident
        [$($generics:tt)*]($($env:ident: $env_ty:ty),*) -> $err:ty {
            $(
                $(#[doc = $doc:literal])*
                $method:ident($arg:ident: $ty:ty) -> $ret:ty $body:block
            )*
        }
    ) => {
        /// Runs one call by name; a malformed one is an `Err`.
        #[allow(non_snake_case)]
        pub $($asyncness)? fn $dispatch<$($generics)*>(
            $($env: $env_ty,)*
            method: &str,
            args: &[Value],
        ) -> Result<Value, $err> {
            match method {
                $(
                    stringify!($method) => {
                        let $arg: $ty = crate::required(method, args, 0).map_err(|e| e.0)?;
                        let value: $ret = $body;
                        Ok(serde_json::to_value(value).map_err(|e| e.to_string())?)
                    }
                )*
                _ => Err(format!("Unknown {} method {method}", $name).into()),
            }
        }

        #[cfg(test)]
        pub(crate) fn $methods(cfg: &ts_rs::Config) -> Vec<crate::typescript::Method> {
            vec![$(
                crate::typescript::Method {
                    name: stringify!($method),
                    docs: &[$($doc),*],
                    params: vec![(stringify!($arg), false, <$ty as ts_rs::TS>::name(cfg))],
                    returns: <$ret as ts_rs::TS>::name(cfg),
                },
            )*]
        }

        #[cfg(test)]
        pub(crate) fn $visit(visitor: &mut impl ts_rs::TypeVisitor) {
            $(
                visitor.visit::<$ty>();
                visitor.visit::<$ret>();
            )*
        }
    };
}

pub mod captions;
pub mod challenges;
pub mod llm;
pub mod sync;
pub mod taal;
#[cfg(test)]
mod typescript;

pub use captions::{dispatch_captions, dispatch_captions_json};
pub use challenges::{dispatch_challenges, dispatch_challenges_json};
pub use llm::{dispatch_llm, dispatch_llm_json};
pub use sync::{dispatch_sync, dispatch_sync_json};
pub use taal::{dispatch_taal, dispatch_taal_json};

/// `-> T` is the value, `-> T
/// undefined` is `None` for a missing row, and no arrow is `void`. The `let`
/// pins the body to the type the table declares.
macro_rules! answer {
    ($body:block;) => {{
        let () = $body?;
        Ok(None)
    }};
    ($body:block; $ret:ty;) => {{
        let value: $ret = $body?;
        Ok(Some(serde_json::to_value(value)?))
    }};
    ($body:block; $ret:ty; undefined) => {{
        let value: Option<$ret> = $body?;
        match value {
            Some(value) => Ok(Some(serde_json::to_value(value)?)),
            None => Ok(None),
        }
    }};
}

/// A type's TypeScript name: the `as "..."` override when the entry gives one.
#[cfg(test)]
macro_rules! ts_name {
    ($cfg:expr, $ty:ty) => {
        <$ty as ts_rs::TS>::name($cfg)
    };
    ($cfg:expr, $ty:ty, $ts:literal) => {
        String::from($ts)
    };
}

/// Visits a type for the generated imports, unless TypeScript names it itself.
#[cfg(test)]
macro_rules! visit_ts {
    ($visitor:expr, $ty:ty) => {
        $visitor.visit::<$ty>()
    };
    ($visitor:expr, $ty:ty, $ts:literal) => {};
}

/// What a method's promise resolves to: `void`, the type, or the type or
/// `undefined`.
#[cfg(test)]
macro_rules! ts_returns {
    ($cfg:expr;) => {
        String::from("void")
    };
    ($cfg:expr; $ret:ty $(, $rts:literal)?;) => {
        ts_name!($cfg, $ret $(, $rts)?)
    };
    ($cfg:expr; $ret:ty $(, $rts:literal)?; undefined) => {
        format!("{} | undefined", ts_name!($cfg, $ret $(, $rts)?))
    };
}

macro_rules! backend {
    (
        |$core:ident| {
            $(
                $(#[doc = $doc:literal])*
                $method:ident(
                    $($arg:ident: $ty:ty $(as $ts:literal)?),*
                    $(; $($opt:ident: $oty:ty $(as $ots:literal)?),*)?
                ) $(-> $ret:ty $(as $rts:literal)? $(| $undefined:ident)?)? $body:block
            )*
        }
    ) => {
        /// Runs one `Backend` method by name. `None` is `undefined`.
        #[allow(non_snake_case, unused_mut, unused_assignments, unused_variables)]
        pub fn dispatch($core: &Core, method: &str, args: &[Value]) -> Result<Option<Value>> {
            match method {
                $(
                    stringify!($method) => {
                        let mut index = 0;
                        $(
                            let $arg: $ty = required(method, args, index)?;
                            index += 1;
                        )*
                        $($(
                            let $opt: Option<$oty> = optional(method, args, index)?;
                            index += 1;
                        )*)?
                        answer!($body; $($ret; $($undefined)?)?)
                    }
                )*
                _ => Err(Error(format!("Unknown backend method {method}"))),
            }
        }

        /// Every method as TypeScript sees it, in table order.
        #[cfg(test)]
        pub(crate) fn methods(cfg: &ts_rs::Config) -> Vec<typescript::Method> {
            vec![$(
                typescript::Method {
                    name: stringify!($method),
                    docs: &[$($doc),*],
                    params: vec![
                        $((stringify!($arg), false, ts_name!(cfg, $ty $(, $ts)?)),)*
                        $($((stringify!($opt), true, ts_name!(cfg, $oty $(, $ots)?)),)*)?
                    ],
                    returns: ts_returns!(cfg; $($ret $(, $rts)?; $($undefined)?)?),
                },
            )*]
        }

        /// Visits every argument and return type the table names.
        #[cfg(test)]
        pub(crate) fn visit_method_types(visitor: &mut impl ts_rs::TypeVisitor) {
            $(
                $(visit_ts!(visitor, $ty $(, $ts)?);)*
                $($(visit_ts!(visitor, $oty $(, $ots)?);)*)?
                $(visit_ts!(visitor, $ret $(, $rts)?);)?
            )*
        }
    };
}

backend! {
    |core| {
        // Profile

        /// The active profile, or `undefined` before onboarding.
        getProfile() -> Profile | undefined {
            core.get_profile()
        }
        /// Every language library, in creation order.
        listProfiles() -> Vec<LanguageProfile> {
            core.list_profiles()
        }
        /// Creates a language library, selects it and answers its id.
        createProfile(profile: Profile) -> String {
            core.create_profile(&profile)
        }
        /// Selects a language library on this device only.
        setActiveProfile(id: String) {
            core.set_active_profile(&id)
        }
        /// Creates or replaces the active profile.
        saveProfile(profile: Profile) {
            core.save_profile(&profile)
        }

        // Knowledge items

        /// Every word with its cards attached, as of now.
        getAllItems() -> Vec<KnowledgeItem> {
            core.get_all_items()
        }
        /// One word with its cards attached.
        getItem(id: String) -> KnowledgeItem | undefined {
            core.get_item(&id)
        }
        /// Adds or edits words by `id`; their `cards` are ignored.
        upsertItems(items: Vec<KnowledgeItem>) {
            core.upsert_items(&items)
        }
        /// Forgets a word, its cards and their reviews.
        deleteItem(id: String) {
            core.delete_item(&id)
        }

        /// Adds the words the library does not have; the same spelling with another reading is another word.
        addWords(words: Vec<NewWord>) -> WordsAdded {
            core.add_words(&words)
        }
        /// Who a model call is written for.
        learner() -> Learner | undefined {
            core.learner()
        }

        // Cards

        /// Grades a word card Again to Easy (1 to 4); `durationMs` runs from front shown to grade.
        reviewCard(card: String, grade: f64, durationMs: f64) -> ReviewFiled {
            core.review_card(&card, grade, durationMs)
        }
        /// Takes one review out of its card's fold.
        undoCardReview(reviewId: String) {
            core.undo_card_review(&reviewId)
        }
        /// Sets a card to `auto` (its rule decides), `active` or `suspended`.
        setCardStatus(card: String, status: CardStatus) {
            core.set_card_status(&card, status)
        }
        /// The review settings, defaults filled in.
        getReviewSettings() -> ReviewSettings {
            core.get_review_settings()
        }
        /// Replaces the review settings whole.
        setReviewSettings(settings: ReviewSettings) {
            core.set_review_settings(&settings)
        }
        /// The Words deck now: learning, reviews, then new cards to the day's limit.
        reviewQueue() -> ReviewQueue {
            core.review_queue()
        }
        /// Each deck's counts; Writing only where the target is Chinese.
        reviewDecks() -> Vec<DeckSummary> {
            core.review_decks()
        }

        // Practice

        /// Starts a practice session, which every method below acts on.
        startPractice(device: PracticeDevice) {
            core.start_practice(device, None);
            Ok::<_, Error>(())
        }
        /// The next challenge, a wait for a batch, or why practice ended; calling again after `ended` retries.
        nextChallenge(conditions: PracticeConditions) -> PracticeStep {
            core.next_challenge(conditions)
        }
        /// Grades and files the answer to the current challenge.
        answerChallenge(answer: ChallengeAnswer) -> Graded {
            core.answer_challenge(&answer)
        }
        /// Files the current challenge as a miss, answering what was right.
        skipChallenge() -> Graded {
            core.skip_challenge()
        }
        /// The current challenge and the answer just given, for `escalate`.
        dispute() -> Dispute | undefined {
            core.dispute()
        }
        /// Counts a wrong answer of this session after all; answers whether anything changed.
        overturnAnswer(challengeId: String, answeredAt: f64) -> bool {
            core.overturn_answer(&challengeId, answeredAt)
        }
        /// Flags the current challenge as broken, never to be served again.
        reportChallenge() {
            core.report_challenge()
        }
        /// One of the current challenge's words heard in an imported video.
        practiceClip() -> Clip | undefined {
            core.practice_clip()
        }
        /// The session so far.
        practiceSummary() -> PracticeSummary {
            core.practice_summary()
        }
        /// What a top-up should ask the model for; settle it with `storeRefill` or `abandonRefill`.
        planRefill() -> RefillPlan | undefined {
            core.plan_refill()
        }
        /// Stores what a refill wrote; answers how many challenges it added.
        storeRefill(id: String, challenges: Vec<Challenge>) -> usize {
            core.store_refill(&id, &challenges)
        }
        /// A refill failed or was cancelled; `message` is shown to the learner.
        abandonRefill(id: String, message: String) {
            core.abandon_refill(&id, &message);
            Ok::<_, Error>(())
        }

        // Whole screens

        /// Everything Home shows, or `undefined` before onboarding.
        home(canGenerate: bool) -> Home | undefined {
            core.home(canGenerate)
        }
        /// Everything Activity shows.
        activity() -> Activity {
            core.activity()
        }

        // Reading texts, word marks and lookups

        /// Stores a text; refuses a body over 1 MiB or two recordings of a kind.
        addText(text: ReadingText) {
            core.add_text(&text)
        }
        /// What a generated text in this style is written from.
        textBrief(style: ReadingStyle) -> TextBrief | undefined {
            core.text_brief(style)
        }
        /// Stores a text the model wrote; answers its id.
        addGeneratedText(title: String, segments: Vec<Segment>; topic: String) -> String {
            core.add_generated_text(title, segments, topic)
        }
        /// Replaces a text's recordings: at most one YouTube link and one file.
        setTextMedia(id: String, media: Vec<ReadingMedia>) {
            core.set_text_media(&id, &media)
        }
        /// Every text whose body this device holds, newest first.
        getTexts() -> Vec<ReadingText> {
            core.get_texts()
        }
        /// One text, or `undefined` when deleted or its body has not arrived.
        getText(id: String) -> ReadingText | undefined {
            core.get_text(&id)
        }
        /// The best YouTube cues to hear one of `terms` in, best first, at most five.
        clipsFor(terms: Vec<String>) -> Vec<Clip> {
            core.clips_for(&terms, None)
        }
        /// Forgets one text for good.
        deleteText(id: String) {
            core.delete_text(&id)
        }

        /// Marks a word known, or takes the mark back.
        markWord(term: String, known: bool) {
            core.mark_word(&term, known)
        }
        /// The terms marked known.
        getKnownTerms() -> Vec<String> {
            core.get_known_terms()
        }
        /// Records that the learner opened a word's card.
        recordLookup(term: String, textId: String; itemId: String) {
            core.record_lookup(&term, &textId, itemId.as_deref())
        }
        /// Records `ms` of active study on a text, begun at `at`.
        recordStudy(textId: String, at: f64, ms: f64) {
            core.record_study(&textId, at, ms)
        }
        /// `recordStudy` for the textbook page viewer.
        recordTextbookStudy(at: f64, ms: f64) {
            core.record_textbook_study(at, ms)
        }
        /// Study per mode and whole local hour from `since`, oldest first; ids agree on every device.
        studySessions(since: f64) -> Vec<StudySession> {
            core.study_sessions(since)
        }

        /// Cuts pasted or uploaded text into segments: one per subtitle cue or paragraph.
        importSource(text: String) -> ImportedSource {
            Ok::<_, Error>(sapling_import::import_source(&text))
        }

        /// Merges speech and on-screen text into one SRT file for `importSource`.
        mergeTranscript(input: TranscriptInput) -> MergedTranscript {
            Ok::<_, Error>(sapling_import::merged_transcript(&input))
        }

        // Character writing

        /// Files one written character as a `write` review; the core grades it.
        recordWriting(practice: WritingPractice) -> ReviewFiled {
            core.record_writing(&practice)
        }
        /// The Writing deck now: owed characters, then up to `newLimit` new ones.
        writingSession(; newLimit: usize) -> Vec<WritingCard> {
            core.writing_session(newLimit)
        }

        // Conversations

        /// Stores a scene, its opener as the first exchange; answers its id.
        addConversation(scenario: ConversationScenario; topic: String) -> String {
            core.start_conversation(scenario, topic)
        }
        /// Appends a learner message and its answer; answers the exchange with its place.
        addExchange(
            conversationId: String,
            learner: ConversationLearnerTurn,
            teacher: ConversationTeacherTurn
        ) -> ConversationExchange {
            core.add_exchange(&conversationId, learner, teacher)
        }
        /// Every conversation, newest first, with its turn count and last activity.
        getConversations() -> Vec<ConversationSummary> {
            core.get_conversations()
        }
        /// One conversation and its transcript, or `undefined` when deleted.
        getConversation(id: String) -> ConversationDetail | undefined {
            core.get_conversation(&id)
        }
        /// Forgets one conversation for good.
        deleteConversation(id: String) {
            core.delete_conversation(&id)
        }

        // Export / import

        /// Empties the whole database, log included.
        resetData() {
            core.reset_data()
        }
        /// The whole log and the objects it references, as an `ExportEnvelope` in JSON.
        exportData() -> String {
            core.export_data()
        }
        /// Merges a v3 or v4 export into the log; a v1 or v2 one replaces the word list.
        importData(json: String) {
            core.import_data(&json)
        }

        // Content objects

        /// Stores objects whose bytes match their hash; answers how many were accepted.
        putObjects(objects: Vec<ContentObject>) -> usize {
            core.put_objects(&objects)
        }
        /// The objects among `hashes` this device holds.
        getObjects(hashes: Vec<String>) -> Vec<ContentObject> {
            core.get_objects(&hashes)
        }
        /// Every object a text's current body names that this device lacks.
        missingObjects() -> Vec<String> {
            core.missing_objects()
        }

        // Sync

        /// The first `limit` events the server has not acknowledged, in log order.
        pendingEvents(limit: f64) -> Vec<RawEvent> {
            core.pending_events(limit as i64)
        }
        /// Stamps the `seq` the server gave each id; answers how many.
        markPushed(seqs: BTreeMap<String, f64>) -> usize {
            core.mark_pushed(&seqs.into_iter().collect::<Vec<_>>())
        }
        /// Applies a pulled page in arrival order; answers how many rows reached the log.
        applyRemote(events: Vec<Value> as "Array<unknown>") -> usize {
            core.apply_remote(&events)
        }
        /// The highest `seq` applied, `0` before the first.
        getPullCursor() -> f64 {
            core.get_pull_cursor()
        }
        /// Moves the pull cursor.
        setPullCursor(cursor: f64) {
            core.set_pull_cursor(cursor)
        }
        /// Clears the push stamps and pull cursor when `room` is not theirs; answers whether it did.
        followSyncRoom(room: String) -> bool {
            core.follow_sync_room(&room)
        }
    }
}

/// [`dispatch`] over the wire: `args_json` is the argument array, the answer
/// is the result as JSON, or `None` for `undefined`.
pub fn dispatch_json(core: &Core, method: &str, args_json: &str) -> Result<Option<String>> {
    let args = arguments(method, args_json).map_err(Error)?;
    Ok(dispatch(core, method, &args)?
        .as_ref()
        .map(Value::to_string))
}

/// Appends local facts from their wire shape — `[{ type, payload }, ...]`, the
/// TypeScript `Fact[]` — in one transaction. What a test rig seeds a store with.
pub fn commit_facts_json(core: &Core, facts_json: &str) -> Result<()> {
    let raw: Vec<Value> = serde_json::from_str(facts_json)
        .map_err(|e| Error(format!("facts are not a JSON array: {e}")))?;
    let mut facts = Vec::with_capacity(raw.len());
    for fact in &raw {
        let type_name = fact
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(|| Error("fact has no `type`".into()))?;
        let kind = EventType::from_name(type_name)
            .ok_or_else(|| Error(format!("unknown event type {type_name}")))?;
        let payload = fact.get("payload").unwrap_or(&Value::Null);
        let parsed: Payload = parse_payload(kind, payload)
            .ok_or_else(|| Error(format!("payload for {type_name} will not parse")))?;
        facts.push(parsed);
    }
    core.commit_all(facts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sapling_db::{Param, Row, Sql};
    use sapling_domain::Utc;

    /// A database that answers nothing: enough to tell "unknown method" from
    /// "known method, wrong arguments".
    struct Silent;

    impl Sql for Silent {
        fn exec(&self, _sql: &str, _params: &[Param]) -> Result<()> {
            Ok(())
        }

        fn query(&self, _sql: &str, _params: &[Param]) -> Result<Vec<Row>> {
            Ok(Vec::new())
        }
    }

    fn silent_core() -> Core {
        Core::new(Box::new(Silent), "dev", || 0.0, || "id".to_owned(), Utc)
    }

    #[test]
    fn an_unknown_method_is_an_error() {
        assert!(matches!(
            dispatch(&silent_core(), "notAMethod", &[]),
            Err(Error(message)) if message == "Unknown backend method notAMethod"
        ));
    }

    #[test]
    fn a_void_method_answers_undefined_and_a_read_answers_json() {
        let core = silent_core();
        assert_eq!(dispatch_json(&core, "resetData", "[]").unwrap(), None);
        assert_eq!(
            dispatch_json(&core, "getKnownTerms", "[]").unwrap(),
            Some("[]".to_owned())
        );
        assert_eq!(dispatch_json(&core, "getProfile", "[]").unwrap(), None);
    }

    #[test]
    fn a_missing_required_argument_is_an_error_not_a_panic() {
        let core = silent_core();
        assert!(dispatch_json(&core, "getItem", "[]").is_err());
        assert!(dispatch_json(&core, "getItem", "[null]").is_err());
        assert!(dispatch_json(&core, "markWord", "[\"木\"]").is_err());
        assert!(dispatch_json(&core, "reviewCard", "[\"read:i\", 3]").is_err());
    }

    #[test]
    fn an_optional_argument_may_be_left_out_or_null() {
        let core = silent_core();
        assert!(dispatch_json(&core, "getAllItems", "[]").is_ok());
        assert!(dispatch_json(&core, "getAllItems", "[null]").is_ok());
        assert!(dispatch_json(&core, "getAllItems", "[{\"withRecentGrades\": true}]").is_ok());
        assert!(dispatch_json(&core, "writingSession", "[]").is_ok());
        assert!(dispatch_json(&core, "writingSession", "[null]").is_ok());
    }

    #[test]
    fn import_source_answers_without_the_database() {
        let answer = dispatch_json(&silent_core(), "importSource", r#"["Hola.\n\nAdiós."]"#)
            .unwrap()
            .unwrap();
        let value: Value = serde_json::from_str(&answer).unwrap();
        assert_eq!(
            value["segments"],
            serde_json::json!([{ "text": "Hola." }, { "text": "Adiós." }])
        );
        assert!(value.get("format").is_none());
    }

    #[test]
    fn facts_parse_by_type() {
        let core = silent_core();
        assert!(commit_facts_json(
            &core,
            r#"[{"type":"itemDeleted","payload":{"itemId":"i1"}}]"#
        )
        .is_ok());
        assert!(commit_facts_json(&core, r#"[{"type":"xpBanked","payload":{}}]"#).is_err());
        assert!(
            commit_facts_json(&core, r#"[{"type":"itemAdded","payload":{"id":"i1"}}]"#).is_err()
        );
    }
}
