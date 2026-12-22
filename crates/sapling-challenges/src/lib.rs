//! The challenge union and everything decided about a challenge: its stored
//! shape, grading, help levels, the difficulty model, serving and refill. No
//! SQL, no model call. `research/` is the calibration command's, outside the
//! wasm build.

#![forbid(unsafe_code)]

pub mod brief;
pub mod fits;
pub mod generation;
pub mod grade;
pub mod help;
#[cfg(test)]
mod invariants;
pub mod kinds;
pub mod legacy;
pub mod local;
pub mod match_pairs;
pub mod matcher;
pub mod model;
pub mod pool;
pub mod ratings;
pub mod replay;
#[cfg(not(target_arch = "wasm32"))]
pub mod research;
pub mod rng;
pub mod schema;
pub mod serve;
pub mod stream;
pub mod text;
pub mod topup;
pub mod types;
pub mod vocabulary;
pub mod word;

pub use kinds::{kind_of, ChallengeKind, Want, WantItem, WireType};
pub use pool::PoolRow;
pub use rng::Rng;
pub use types::{
    Challenge, ChallengeAnswer, ChallengeScreen, ChallengeType, Direction, Feedback, Graded,
    Served, STORED_TYPES,
};
pub use word::Word;
