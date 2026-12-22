//! The two display facts a render reads synchronously, so they run in the
//! window's own wasm.

use serde::Deserialize;
use serde_json::Value;
use ts_rs::TS;

use sapling_challenges::word::{hide_reading_probability, maturity_for_strength, Maturity};

use crate::arguments;

#[derive(Debug, Deserialize, TS)]
pub struct StrengthArgs {
    pub strength: f64,
}

calls! {
    [] "challenges" dispatch_challenges challenge_methods visit_challenge_types
    []() -> String {
        /// A word's maturity bucket, from its strength.
        maturityOf(args: StrengthArgs) -> Maturity {
            maturity_for_strength(args.strength)
        }
        /// The chance the reader hides a word's reading at this strength.
        hideReadingProbability(args: StrengthArgs) -> f64 {
            hide_reading_probability(args.strength)
        }
    }
}

/// [`dispatch_challenges`] over the wire: JSON in and out, an `Err` as plain text.
pub fn dispatch_challenges_json(method: &str, args_json: &str) -> Result<String, String> {
    let args = arguments(method, args_json)?;
    Ok(dispatch_challenges(method, &args)?.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_answers_json_and_a_malformed_one_plain_text() {
        let call = dispatch_challenges_json;
        let solid = call("maturityOf", r#"[{"strength":0.9}]"#);
        assert_eq!(solid.unwrap(), "\"solid\"");
        assert_eq!(
            call("nope", "[{}]").unwrap_err(),
            "Unknown challenges method nope"
        );
        assert!(call("maturityOf", "[{}]")
            .unwrap_err()
            .starts_with("maturityOf: argument 0"));
    }
}
