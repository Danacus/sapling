//! Sapling's database: the event log stored, merged into read tables and read
//! back, with every `Backend` method on [`Core`], over the [`Sql`] seam.

#![forbid(unsafe_code)]

pub mod cards;
mod clips;
mod conversations;
pub mod core;
pub mod export;
mod items;
mod learned;
mod materialize;
mod meta;
mod objects;
pub mod practice;
pub mod profiles;
pub mod schema;
pub mod screens;
pub mod sql;
mod study;
mod sync_log;
mod texts;
mod vocabulary;
pub mod writing;

pub use crate::clips::{Clip, TIER_CAP};
pub use crate::core::Core;
pub use crate::sql::{Error, Param, Result, Row, Sql, SqlValue};
