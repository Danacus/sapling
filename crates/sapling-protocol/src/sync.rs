//! The sync client by name. A cycle never fails: an `Err` is a malformed call.

use serde::Deserialize;
use serde_json::Value;
use ts_rs::TS;

use sapling_sync::{PairOutcome, SyncOutcome, SyncProbeResult, SyncStore, Transport};

use crate::arguments;

/// Where the relay is and who is asking. The phrase may be in any form a
/// learner typed; the client normalises it.
#[derive(Debug, Deserialize, TS)]
pub struct SyncArgs {
    pub url: String,
    pub phrase: String,
}

calls! {
    [async] "sync" dispatch_sync sync_methods visit_sync_types
    [T: Transport, S: SyncStore](transport: &T, store: &S) -> String {
        /// One whole cycle: push, stamp, pull, apply, advance the cursor.
        runSync(args: SyncArgs) -> SyncOutcome {
            sapling_sync::run(transport, store, &args.url, &args.phrase).await
        }
        /// One cycle, then whether a profile came down the log. Never writes one.
        pairDevice(args: SyncArgs) -> PairOutcome {
            sapling_sync::pair(transport, store, &args.url, &args.phrase).await
        }
        /// An empty pull: whether this device could connect, and if not, why.
        probeSync(args: SyncArgs) -> SyncProbeResult {
            sapling_sync::probe(transport, &args.url, &args.phrase).await
        }
    }
}

/// [`dispatch_sync`] over the wire: JSON in and out, an `Err` as plain text.
pub async fn dispatch_sync_json<T: Transport, S: SyncStore>(
    transport: &T,
    store: &S,
    method: &str,
    args_json: &str,
) -> Result<String, String> {
    let args = arguments(method, args_json)?;
    let answer = dispatch_sync(transport, store, method, &args).await?;
    Ok(answer.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sapling_domain::{Store, StoreResult};
    use sapling_sync::relay::MemoryRelay;
    use sapling_sync::{Request, Response};
    use serde_json::json;
    use std::future::{ready, Future};

    /// A store with nothing in it.
    struct Empty;

    impl Store for Empty {
        fn call(&self, method: &str, _: Value) -> impl Future<Output = StoreResult<Value>> {
            ready(Ok(match method {
                "pendingEvents" | "getObjects" | "missingObjects" => json!([]),
                "followSyncRoom" => json!(false),
                "getProfile" | "setPullCursor" => Value::Null,
                _ => json!(0),
            }))
        }
    }

    struct Offline;

    impl Transport for Offline {
        fn send(&self, _: Request) -> impl Future<Output = Result<Response, String>> {
            ready(Err("offline".to_owned()))
        }
    }

    const ARGS: &str = r#"[{"url":"https://sync.example","phrase":"abcde-fghjk-mnpqr-stvwx"}]"#;

    fn call(transport: &impl Transport, method: &str, args: &str) -> Result<Value, String> {
        pollster::block_on(dispatch_sync_json(transport, &Empty, method, args))
            .map(|answer| serde_json::from_str(&answer).unwrap())
    }

    #[test]
    fn a_cycle_answers_its_outcome_as_json() {
        let answer = call(&MemoryRelay::default(), "runSync", ARGS).unwrap();
        assert_eq!(
            answer,
            json!({ "ok": true, "pushed": 0, "pulled": 0, "summary": "Already up to date." })
        );
    }

    #[test]
    fn a_failure_is_still_an_answer() {
        let answer = call(&Offline, "pairDevice", ARGS).unwrap();
        assert_eq!(answer["ok"], false);
        assert_eq!(answer["message"], "Could not reach the sync server.");
        assert_eq!(
            call(&Offline, "probeSync", ARGS).unwrap()["reason"],
            "unreachable"
        );
    }

    #[test]
    fn a_malformed_call_is_plain_text() {
        let relay = MemoryRelay::default();
        assert_eq!(
            call(&relay, "nope", "[]").unwrap_err(),
            "Unknown sync method nope"
        );
        assert!(call(&relay, "runSync", "[]")
            .unwrap_err()
            .starts_with("runSync: argument 0"));
    }
}
