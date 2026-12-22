//! The use cases around a model call, by name, over the host's [`Transport`]
//! and the core as a [`Store`].

use serde_json::{json, Value};

use sapling_challenges::vocabulary::NewWord;
use sapling_domain::types::ConversationExchange;
use sapling_llm::chat::{self, AssistantTurn, ChatArgs};
use sapling_llm::conversation::{self, ScenarioArgs, TurnArgs};
use sapling_llm::escalation::{self, EscalationArgs, Explanation};
use sapling_llm::gloss::{self, GlossWordsArgs, GlossedWord};
use sapling_llm::lesson::TopUpArgs;
use sapling_llm::reading::{
    self, GlossEntry, LookupWordArgs, TranslateLineArgs, WriteTextArgs, WrittenText,
};
use sapling_llm::top_up::{self, TopUpResult};
use sapling_llm::word_batch::{self, WordGridArgs};
use sapling_llm::{Failure, Llm, Store, Transport};

use crate::arguments;

calls! {
    [async] "llm" dispatch_llm llm_methods visit_llm_types
    [T: Transport, S: Store](llm: &Llm<T>, store: &S) -> Failure {
        /// Writes what practice is short of into the pool. Reports progress.
        topUp(args: TopUpArgs) -> TopUpResult {
            top_up::top_up(llm, store, &args).await?
        }
        /// One question about the answer just given, which may overturn it.
        escalate(args: EscalationArgs) -> Explanation {
            escalation::escalate(llm, store, &args).await?
        }
        /// Writes a text out of the learner's own words into the library.
        writeText(args: WriteTextArgs) -> WrittenText {
            reading::write_text(llm, store, &args).await?
        }
        /// One word explained in the sentence it stands in.
        lookUpWord(args: LookupWordArgs) -> GlossEntry {
            reading::look_up_word(llm, store, &args).await?
        }
        /// One segment in the learner's native language.
        translateLine(args: TranslateLineArgs) -> String {
            reading::translate_line(llm, store, &args).await?
        }
        /// Meanings for the words a learner picked from a text, each in its sentence.
        glossWords(args: GlossWordsArgs) -> Vec<GlossedWord> {
            gloss::gloss_words(llm, store, &args).await?
        }
        /// New words for "Check what you know"; none is added.
        wordGrid(args: WordGridArgs) -> Vec<NewWord> {
            word_batch::word_grid(llm, store, &args).await?
        }
        /// One chat-assistant turn, with the word-list tools.
        sendChatMessage(args: ChatArgs) -> AssistantTurn {
            chat::send(llm, store, &args).await?
        }
        /// Writes the scene a conversation plays; answers the conversation's id.
        startConversation(args: ScenarioArgs) -> String {
            conversation::start(llm, store, &args).await?
        }
        /// Plays one exchange and stores it.
        sendTurn(args: TurnArgs) -> ConversationExchange {
            conversation::send(llm, store, &args).await?
        }
    }
}

/// Answers `{result, usage?}`. An `Err` is the `LlmError` as JSON, or plain
/// text for a malformed call or a failing store.
pub async fn dispatch_llm_json<T: Transport, S: Store>(
    llm: &Llm<T>,
    store: &S,
    method: &str,
    args_json: &str,
) -> Result<String, String> {
    let args = arguments(method, args_json)?;
    match dispatch_llm(llm, store, method, &args).await {
        Ok(result) => {
            let mut answer = json!({ "result": result });
            if llm.usage().requests > 0 {
                answer["usage"] = json!(llm.usage());
            }
            Ok(answer.to_string())
        }
        Err(Failure::Model(error)) => Err(json!(error).to_string()),
        Err(Failure::Store(error)) => Err(error.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sapling_llm::StoreError;
    use sapling_llm::{HttpRequest, HttpResponse, StoreResult};
    use std::future::{ready, Future};

    struct Offline;

    impl Transport for Offline {
        fn post(&self, _: HttpRequest) -> impl Future<Output = Result<HttpResponse, String>> {
            ready(Err("offline".to_owned()))
        }
    }

    /// Answers `learner`, and refuses everything else.
    struct OnlyLearner;

    impl Store for OnlyLearner {
        fn call(&self, method: &str, _: Value) -> impl Future<Output = StoreResult<Value>> {
            ready(match method {
                "learner" => Ok(json!({
                    "profile": { "nativeLanguage": "English", "targetLanguage": "Spanish" },
                    "wordCount": 0
                })),
                _ => Err(StoreError(format!("{method} refused"))),
            })
        }
    }

    fn call(endpoint: Option<&str>, method: &str, args: &str) -> Result<Value, String> {
        let endpoint = endpoint.map(|json| serde_json::from_str(json).unwrap());
        let llm = Llm::new(Offline, endpoint);
        pollster::block_on(dispatch_llm_json(&llm, &OnlyLearner, method, args))
            .map(|answer| serde_json::from_str(&answer).unwrap())
    }

    #[test]
    fn a_mock_call_answers_its_result_and_no_usage() {
        let answer = call(None, "translateLine", r#"[{"text":"Hola."}]"#).unwrap();
        assert_eq!(answer, json!({ "result": "(translation of \"Hola.\")" }));
    }

    #[test]
    fn a_model_failure_is_its_error_as_json() {
        let live = Some(r#"{"apiKey":"k","model":"m"}"#);
        let error = call(live, "translateLine", r#"[{"text":"Hola."}]"#).unwrap_err();
        let error: Value = serde_json::from_str(&error).unwrap();
        assert_eq!(error["kind"], "network");
    }

    #[test]
    fn a_failing_store_and_a_malformed_call_are_plain_text() {
        assert_eq!(
            call(None, "topUp", "[{}]").unwrap_err(),
            "planRefill refused"
        );
        assert_eq!(
            call(None, "nope", "[]").unwrap_err(),
            "Unknown llm method nope"
        );
        assert!(call(None, "lookUpWord", "[]")
            .unwrap_err()
            .starts_with("lookUpWord: argument 0"));
    }
}
