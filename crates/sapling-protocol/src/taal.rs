//! The Taal client by name, like the `sync!` table. A refused or unreachable
//! Taal is an answer, so an `Err` here is only a malformed call.

use serde_json::Value;

use sapling_taal::{TaalOutcome, TaalPushArgs, TaalStore, Transport};

use crate::arguments;

calls! {
    [async] "taal" dispatch_taal taal_methods visit_taal_types
    [T: Transport, S: TaalStore](transport: &T, store: &S) -> String {
        /// The active profile's study sessions since the watermark's re-send
        /// margin, in batches of 100; the new watermark when all landed.
        pushTaal(args: TaalPushArgs) -> TaalOutcome {
            sapling_taal::push(transport, store, &args).await
        }
    }
}

/// [`dispatch_taal`] over the wire: JSON in and out, an `Err` as plain text.
pub async fn dispatch_taal_json<T: Transport, S: TaalStore>(
    transport: &T,
    store: &S,
    method: &str,
    args_json: &str,
) -> Result<String, String> {
    let args = arguments(method, args_json)?;
    let answer = dispatch_taal(transport, store, method, &args).await?;
    Ok(answer.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sapling_domain::types::StudySession;
    use sapling_taal::{Request, Response};
    use std::future::{ready, Future};

    struct Empty;

    impl TaalStore for Empty {
        fn study_sessions(
            &self,
            _: f64,
        ) -> impl Future<Output = Result<Vec<StudySession>, String>> {
            ready(Ok(Vec::new()))
        }
    }

    struct Offline;

    impl Transport for Offline {
        fn send(&self, _: Request) -> impl Future<Output = Result<Response, String>> {
            ready(Err("offline".to_owned()))
        }
    }

    fn call(method: &str, args: &str) -> Result<Value, String> {
        pollster::block_on(dispatch_taal_json(&Offline, &Empty, method, args))
            .map(|answer| serde_json::from_str(&answer).unwrap())
    }

    #[test]
    fn a_push_answers_its_outcome_as_json() {
        let code = format!("{}.{}", "a".repeat(20), "b".repeat(32));
        let args = serde_json::json!([{ "code": code, "profile": "p", "now": 5 }]).to_string();
        assert_eq!(
            call("pushTaal", &args).unwrap(),
            serde_json::json!({
                "status": "ok", "sent": 0, "pushedThrough": 5.0, "message": "Nothing new to send."
            })
        );
        let junk = r#"[{"code":"x","profile":"p","now":5}]"#;
        assert_eq!(call("pushTaal", junk).unwrap()["status"], "invalid");
    }

    #[test]
    fn a_malformed_call_is_plain_text() {
        assert_eq!(call("nope", "[]").unwrap_err(), "Unknown taal method nope");
        assert!(call("pushTaal", "[]")
            .unwrap_err()
            .starts_with("pushTaal: argument 0"));
    }
}
