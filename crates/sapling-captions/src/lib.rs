//! A YouTube video's caption tracks over an HTTP transport the host lends.
//! Nothing here parses one: `json3` goes to `sapling-import` verbatim.

#![forbid(unsafe_code)]

pub mod innertube;
#[cfg(feature = "native")]
pub mod native;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One caption track a video carries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CaptionTrack {
    /// YouTube's language code for it.
    pub lang: String,
    /// What to call it on screen: YouTube's name, or the code where it has none.
    pub name: String,
    /// Speech recognition rather than written by a person — usually
    /// unpunctuated and cued word by word.
    pub auto: bool,
}

/// What a video turned out to have.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CaptionsListing {
    pub id: String,
    pub title: String,
    /// Manual tracks first, then the automatic ones.
    pub tracks: Vec<CaptionTrack>,
}
