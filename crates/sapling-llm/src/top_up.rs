//! `topUp`: the core plans what practice is short of, the model writes it, the
//! core stores it. Whatever goes wrong, the plan's words are given back.

use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use sapling_challenges::brief::RefillPlan;

use crate::client::{ErrorKind, Llm, Transport};
use crate::lesson::{generate_batch, TopUpArgs};
use crate::{Failure, Outcome, Store};

const CANCELLED: &str = "Writing more challenges was cancelled.";

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TopUpResult {
    pub added: usize,
    /// Requests that contributed nothing even after their retry.
    pub failed_requests: u32,
}

pub async fn top_up<T: Transport, S: Store>(
    llm: &Llm<T>,
    store: &S,
    args: &TopUpArgs,
) -> Outcome<TopUpResult> {
    let plan: Option<RefillPlan> = store.ask("planRefill", json!([])).await?;
    let Some(plan) = plan else {
        return Ok(TopUpResult::default());
    };
    let written = write(llm, store, &plan, args).await;
    if let Err(failure) = &written {
        let message = match failure {
            Failure::Model(error) if error.kind == ErrorKind::Cancelled => CANCELLED,
            failure => failure.message(),
        };
        // The first failure is the one to report.
        let _ = store
            .ask::<()>("abandonRefill", json!([plan.id, message]))
            .await;
    }
    written
}

async fn write<T: Transport, S: Store>(
    llm: &Llm<T>,
    store: &S,
    plan: &RefillPlan,
    args: &TopUpArgs,
) -> Outcome<TopUpResult> {
    let batch = generate_batch(llm, &plan.request, args).await?;
    let added = store
        .ask("storeRefill", json!([plan.id, batch.challenges]))
        .await?;
    Ok(TopUpResult {
        added,
        failed_requests: batch.failed_requests,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::fake::{live, status, Fake};
    use crate::client::CANCELLED as STOPPED;
    use crate::testing::TestStore;
    use pollster::block_on;
    use serde_json::Value;

    fn practising() -> TestStore {
        let store = TestStore::new("Spanish");
        for term in ["perro", "gato", "casa", "pan", "agua", "mesa"] {
            let id = store.word(term, None);
            store.core("reviewCard", json!([format!("read:{id}"), 3, 0]));
        }
        store.core(
            "startPractice",
            json!([{ "romanizationMode": "on", "audio": false, "readings": false }]),
        );
        store
    }

    fn next(store: &TestStore) -> Value {
        store.core(
            "nextChallenge",
            json!([{ "canWrite": true, "refilling": false }]),
        )
    }

    #[test]
    fn it_writes_what_the_waiting_word_needs() {
        let store = practising();
        assert_eq!(next(&store), json!({ "kind": "waiting", "refill": true }));
        let fake = Fake::default();
        let mock = Llm::new(&fake, None);
        let result = block_on(top_up(&mock, &store, &TopUpArgs::default())).unwrap();
        assert!(result.added > 0);
        assert_eq!(result.failed_requests, 0);
        assert_eq!(next(&store)["kind"], "challenge");
    }

    #[test]
    fn without_a_plan_nothing_is_asked() {
        let fake = Fake::default();
        let result = block_on(top_up(
            &live(&fake),
            &TestStore::new("Spanish"),
            &TopUpArgs::default(),
        ));
        assert_eq!(result.unwrap(), TopUpResult::default());
        assert!(fake.requests.borrow().is_empty());
    }

    #[test]
    fn a_failure_gives_the_words_back_and_practice_says_why() {
        for (response, said) in [
            (Err(STOPPED.to_owned()), CANCELLED),
            (Ok(status(429, "")), "OpenRouter is rate-limiting this key."),
        ] {
            let store = practising();
            let fake = Fake::new(vec![response]);
            let one = TopUpArgs {
                items_per_request: Some(99),
                ..TopUpArgs::default()
            };
            assert!(block_on(top_up(&live(&fake), &store, &one)).is_err());
            let ended = next(&store);
            assert_eq!(ended["reason"], "writeFailed");
            assert!(ended["message"].as_str().unwrap().starts_with(said));
            assert!(!store.core("planRefill", json!([])).is_null());
        }
    }

    #[test]
    fn a_batch_that_cannot_be_stored_is_given_back_too() {
        let store = practising();
        store.break_method("storeRefill", "The disk is full.");
        let fake = Fake::default();
        let error = block_on(top_up(
            &Llm::new(&fake, None),
            &store,
            &TopUpArgs::default(),
        ))
        .unwrap_err();
        assert_eq!(error.message(), "The disk is full.");
        assert_eq!(next(&store)["message"], "The disk is full.");
    }
}
