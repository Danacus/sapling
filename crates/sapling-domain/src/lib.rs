//! Sapling's event log as a contract: the events, the types they and the
//! `Backend` reads carry, and what a host lends. No SQL, no merge rule.

#![forbid(unsafe_code)]

/// `ALL`, `as_str` and `from_name` for an enum stored by name.
macro_rules! names {
    ($of:ident { $($variant:ident => $name:literal),+ $(,)? }) => {
        impl $of {
            pub const ALL: [$of; [$($name),+].len()] = [$($of::$variant),+];

            pub fn as_str(self) -> &'static str {
                match self {
                    $($of::$variant => $name),+
                }
            }

            pub fn from_name(name: &str) -> Option<$of> {
                match name {
                    $($name => Some($of::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

pub mod cards;
pub mod day;
pub mod events;
pub mod objects;
pub mod store;
pub mod types;
pub mod writing;

pub use crate::day::{LocalDay, Utc};
pub use crate::store::{Store, StoreError, StoreResult};
