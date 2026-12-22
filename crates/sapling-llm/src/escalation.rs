//! The learner disputes the answer just graded, or asks why. A reply that is
//! not unambiguously `{answer, overturn}` is prose and never overturns.

use serde::{Deserialize, Serialize};
use serde_json::json;
use ts_rs::TS;

use sapling_challenges::brief::Dispute;

use crate::client::{ChatRequest, Llm, Message, Transport};
use crate::json::parse_reply;
use crate::kinds::{llm_kinds, Lesson};
use crate::{needed, non_blank, Outcome, Store};

const PROMPT: &str = include_str!("../prompts/escalation.txt");
const MOCK: &str = include_str!("../fixtures/escalation.txt");

pub const DEFAULT_QUESTION: &str = "Explain the correct answer and whether my answer should count.";

#[derive(Debug, Clone, Default, Deserialize, TS)]
pub struct EscalationArgs {
    #[serde(default)]
    #[ts(optional)]
    pub question: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct Explanation {
    /// Plain text, in the learner's native language.
    pub answer: String,
    /// The answer counts from now on.
    pub overturned: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct EscalationReply {
    pub answer: String,
    pub overturn: bool,
}

pub fn escalation_messages(dispute: &Dispute, question: Option<&str>) -> Vec<Message> {
    let glosses: Vec<&str> = llm_kinds()
        .filter_map(|kind| kind.spec().escalation_spec.as_deref())
        .collect();
    let system: Vec<String> = PROMPT
        .lines()
        .map(|line| match line {
            "{glosses}" => glosses.join(" "),
            _ => line
                .replace("{native}", &dispute.profile.native_language)
                .replace("{target}", &dispute.profile.target_language),
        })
        .collect();
    let context = json!({
        "challenge": dispute.challenge,
        "shown": dispute.shown,
        "answerGiven": dispute.answer_given,
        "verdict": dispute.verdict,
    });
    let question = non_blank(question).unwrap_or(DEFAULT_QUESTION);
    vec![
        Message::System(system.join(" ")),
        Message::User(format!("{context}\nQuestion: {question}")),
    ]
}

pub fn parse_escalation(raw: &str) -> EscalationReply {
    let text = raw.trim();
    match parse_reply::<EscalationReply>(text) {
        Some(reply) if !reply.answer.trim().is_empty() => EscalationReply {
            answer: reply.answer.trim().to_owned(),
            overturn: reply.overturn,
        },
        _ => EscalationReply {
            answer: text.to_owned(),
            overturn: false,
        },
    }
}

/// The mock never overturns: a flipped grade without a model would corrupt the
/// difficulty model.
fn mock(dispute: &Dispute) -> String {
    let verdict = json!(dispute.verdict);
    let answer = MOCK
        .trim_end()
        .replace(
            "{answer}",
            non_blank(Some(&dispute.answer_given)).unwrap_or("—"),
        )
        .replace("{verdict}", verdict.as_str().unwrap_or_default())
        .replace("{native}", &dispute.profile.native_language);
    json!({ "answer": answer, "overturn": false }).to_string()
}

/// The overturn names the answer it was asked about: the learner may have
/// moved on to another challenge while the model wrote.
pub async fn escalate<T: Transport, S: Store>(
    llm: &Llm<T>,
    store: &S,
    args: &EscalationArgs,
) -> Outcome<Explanation> {
    let dispute: Dispute = needed(
        store.ask("dispute", json!([])).await?,
        "There is no answer to explain.",
    )?;
    let request = ChatRequest {
        messages: escalation_messages(&dispute, args.question.as_deref()),
        // Generous: a thinking model spends against the cap before the JSON starts.
        max_tokens: Some(1500),
        temperature: Some(0.3),
        ..ChatRequest::default()
    };
    let completion = llm.complete_or_mock(&request, || mock(&dispute)).await?;
    let reply = parse_escalation(&completion.content);
    let answer = json!([dispute.challenge.id(), dispute.answered_at]);
    Ok(Explanation {
        answer: reply.answer,
        overturned: reply.overturn && store.ask("overturnAnswer", answer).await?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::fake::{live, Fake};
    use crate::kinds::WireType;
    use crate::testing::TestStore;
    use pollster::block_on;
    use serde_json::Value;

    /// A session whose first challenge, a typed translation, was answered wrong.
    fn answered() -> TestStore {
        let store = TestStore::new("Spanish");
        for term in ["uno", "dos"] {
            let id = store.word(term, None);
            store.core("reviewCard", json!([format!("read:{id}"), 3, 0]));
        }
        let device = json!([{ "romanizationMode": "on", "audio": false, "readings": false }]);
        store.core("startPractice", device);
        let plan = store.core("planRefill", json!([]));
        let rows: Vec<Value> = store
            .items()
            .iter()
            .map(|item| {
                json!({
                    "id": format!("c-{}", item["id"].as_str().unwrap()),
                    "type": "typed-translation", "direction": "toNative",
                    "prompt": item["term"], "acceptedAnswers": [item["meaning"]],
                    "itemIds": [item["id"]],
                })
            })
            .collect();
        store.core("storeRefill", json!([plan["id"], rows]));
        answer_next(&store);
        store
    }

    fn answer_next(store: &TestStore) {
        let step = store.core(
            "nextChallenge",
            json!([{ "canWrite": false, "refilling": false }]),
        );
        assert_eq!(step["kind"], "challenge", "{step}");
        let wrong = json!([{ "type": "typed-translation", "answer": { "text": "zzz" } }]);
        assert_eq!(store.core("answerChallenge", wrong)["verdict"], "wrong");
    }

    fn accepted(store: &TestStore) -> Value {
        store.core("practiceSummary", json!([]))["accepted"].clone()
    }

    fn dispute(store: &TestStore) -> Dispute {
        serde_json::from_value(store.core("dispute", json!([]))).unwrap()
    }

    fn contents(messages: &[Message]) -> (String, String) {
        match messages {
            [Message::System(system), Message::User(user)] => (system.clone(), user.clone()),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_prompt_names_the_languages_glosses_the_tile_types_and_carries_the_view() {
        let dispute = dispute(&answered());
        let (system, user) = contents(&escalation_messages(&dispute, None));
        assert!(system.starts_with(
            "You are a precise language tutor. The learner speaks English and is learning Spanish."
        ));
        assert!(system.contains("at most 120 words"));
        for kind in [
            WireType::SpotError,
            WireType::WordOrder,
            WireType::MultiCloze,
        ] {
            assert!(system.contains(kind.spec().escalation_spec.as_deref().unwrap()));
        }
        assert!(!system.contains('\n') && !system.contains("{glosses}"));
        let (context, question) = user.split_once('\n').unwrap();
        let context: Value = serde_json::from_str(context).unwrap();
        assert_eq!(context["shown"]["type"], "typed-translation");
        assert_eq!(context["answerGiven"], "zzz");
        assert_eq!(context["verdict"], "wrong");
        assert_eq!(question, format!("Question: {DEFAULT_QUESTION}"));

        let (_, user) = contents(&escalation_messages(&dispute, Some(" Why? ")));
        assert!(user.ends_with("\nQuestion: Why?"));
    }

    #[test]
    fn a_reply_is_read_strictly_and_degrades_to_prose() {
        assert_eq!(
            parse_escalation("Sure: ```json\n{\"answer\":\" Yes. \",\"overturn\":true}\n```"),
            EscalationReply {
                answer: "Yes.".into(),
                overturn: true
            }
        );
        let prose = parse_escalation(" It should count. ");
        assert_eq!(
            (prose.answer.as_str(), prose.overturn),
            ("It should count.", false)
        );
        assert!(!parse_escalation(r#"{"answer":"x","overturn":"yes"}"#).overturn);
    }

    #[test]
    fn a_reply_that_agrees_makes_the_answer_count() {
        let store = answered();
        let fake = Fake::replying(r#"{"answer":"Counts.","overturn":true}"#);
        let reply = block_on(escalate(&live(&fake), &store, &EscalationArgs::default())).unwrap();
        assert!(reply.overturned);
        assert_eq!(fake.body(0)["max_tokens"], 1500);
        assert!(fake.body(0).get("response_format").is_none());
        assert_eq!(accepted(&store), 1);
    }

    /// A learner who answers the next challenge while the model is writing.
    struct Impatient<'a>(&'a TestStore);

    impl Transport for Impatient<'_> {
        fn post(
            &self,
            _: crate::HttpRequest,
        ) -> impl std::future::Future<Output = Result<crate::HttpResponse, String>> {
            answer_next(self.0);
            let content = r#"{"answer":"Counts.","overturn":true}"#;
            std::future::ready(Ok(crate::client::fake::ok(
                json!({ "choices": [{ "message": { "content": content } }] }),
            )))
        }
    }

    #[test]
    fn a_reply_after_the_learner_moved_on_leaves_the_new_answer_alone() {
        let store = answered();
        let endpoint = serde_json::from_str(r#"{"apiKey":"k","model":"m"}"#).unwrap();
        let llm = Llm::new(Impatient(&store), Some(endpoint));
        assert!(
            block_on(escalate(&llm, &store, &EscalationArgs::default()))
                .unwrap()
                .overturned
        );
        assert_eq!(accepted(&store), 1);
        assert_eq!(json!(dispute(&store).verdict), "wrong");
    }

    #[test]
    fn the_mock_never_overturns_and_there_must_be_an_answer() {
        let store = answered();
        let fake = Fake::default();
        let mock = Llm::new(&fake, None);
        let ask = |store| block_on(escalate(&mock, store, &EscalationArgs::default()));
        let reply = ask(&store).unwrap();
        assert!(!reply.overturned);
        assert!(reply.answer.contains("\"zzz\" was graded \"wrong\""));
        store.core(
            "startPractice",
            json!([{ "romanizationMode": "on", "audio": false, "readings": false }]),
        );
        assert!(ask(&store).is_err());
    }
}
