//! The `meta` table: what this device keeps outside the log.

use crate::sql::{Param, Result, Sql};
use sapling_domain::events::PROFILE_ID;

/// The library selected on this device. Never synced: choosing Japanese on a
/// phone must not switch a laptop away from Spanish.
pub const ACTIVE_PROFILE: &str = "activeProfile";

/// `DERIVED_SCHEMA_VERSION` as of the last rebuild.
pub const DERIVED_SCHEMA: &str = "derivedSchema";

/// The highest `seq` pulled.
pub const PULL_CURSOR: &str = "pullCursor";

/// The relay room the pull cursor and the events' `seq` stamps belong to.
pub const SYNC_ROOM: &str = "syncRoom";

pub fn read(sql: &dyn Sql, key: &str) -> Result<Option<String>> {
    match sql.row("SELECT value FROM meta WHERE key = ?", &[Param::text(key)])? {
        Some(row) => Ok(row.opt_text("value")?.map(str::to_owned)),
        None => Ok(None),
    }
}

pub fn write(sql: &dyn Sql, key: &str, value: &str) -> Result<()> {
    sql.exec(
        "INSERT INTO meta (key, value) VALUES (?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        &[Param::text(key), Param::text(value)],
    )
}

pub fn active_profile_id(sql: &dyn Sql) -> Result<String> {
    Ok(read(sql, ACTIVE_PROFILE)?.unwrap_or_else(|| PROFILE_ID.to_owned()))
}
