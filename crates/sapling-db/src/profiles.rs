//! The language libraries: one is active on this device, and the read tables
//! hold only that one.

use serde::Serialize;
use ts_rs::TS;

use crate::core::Core;
use crate::meta::{self, active_profile_id};
use crate::sql::{Error, Param, Result};
use sapling_domain::events::Payload;
use sapling_domain::types::{Aim, Level, Profile};

/// One language library, as the switcher lists it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LanguageProfile {
    pub id: String,
    pub native_language: String,
    pub target_language: String,
    pub active: bool,
}

impl Core {
    pub fn list_profiles(&self) -> Result<Vec<LanguageProfile>> {
        let active = active_profile_id(self.sql())?;
        self.query(
            "SELECT id, nativeLanguage, targetLanguage FROM profile ORDER BY createdAt, id",
            &[],
        )?
        .iter()
        .map(|row| {
            Ok(LanguageProfile {
                id: row.text("id")?.to_owned(),
                native_language: row.text("nativeLanguage")?.to_owned(),
                target_language: row.text("targetLanguage")?.to_owned(),
                active: row.text("id")? == active,
            })
        })
        .collect()
    }

    pub fn create_profile(&self, profile: &Profile) -> Result<String> {
        self.drop_practice();
        let id = self.new_id();
        let created = Payload::ProfileUpdated(profile.clone());
        self.commit_events(vec![(self.now(), created)], || {
            meta::write(self.sql(), meta::ACTIVE_PROFILE, &id)?;
            self.materializer().rebuild()
        })?;
        Ok(id)
    }

    pub fn set_active_profile(&self, id: &str) -> Result<()> {
        self.drop_practice();
        if !self
            .sql()
            .exists("SELECT 1 FROM profile WHERE id = ?", &[Param::text(id)])?
        {
            return Err(Error("That language profile does not exist.".into()));
        }
        self.sql().transaction(|| {
            meta::write(self.sql(), meta::ACTIVE_PROFILE, id)?;
            self.materializer().rebuild()
        })
    }

    pub fn get_profile(&self) -> Result<Option<Profile>> {
        let id = active_profile_id(self.sql())?;
        let Some(row) = self
            .sql()
            .row("SELECT * FROM profile WHERE id = ?", &[Param::text(id)])?
        else {
            return Ok(None);
        };
        Ok(Some(Profile {
            native_language: row.text("nativeLanguage")?.to_owned(),
            target_language: row.text("targetLanguage")?.to_owned(),
            native_language_tag: row.opt_text("nativeLanguageTag")?.map(str::to_owned),
            target_language_tag: row.opt_text("targetLanguageTag")?.map(str::to_owned),
            level: row.named("level", Level::from_name)?,
            interests: row.json("interests")?,
            about: row.opt_text("about")?.map(str::to_owned),
            model: row.text("model")?.to_owned(),
            created_at: row.f64("createdAt")?,
            aim: row.opt_named("aim", Aim::from_name)?,
        }))
    }

    pub fn save_profile(&self, profile: &Profile) -> Result<()> {
        self.commit(Payload::ProfileUpdated(profile.clone()))
    }
}
