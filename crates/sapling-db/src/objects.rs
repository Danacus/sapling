//! Content objects: immutable bytes under the hash they verify against, beside
//! the log. Storing one is no event; a text that names it becomes readable.

use serde_json::Value;

use crate::core::Core;
use crate::schema::MISSING_OBJECTS;
use crate::sql::{texts, Param, Result};
use sapling_domain::objects::ContentObject;

/// Whether an object from outside may be kept: its bytes are its name's, and JSON.
pub(crate) fn acceptable(object: &ContentObject) -> bool {
    object.verifies() && serde_json::from_str::<Value>(&object.bytes).is_ok()
}

impl Core {
    /// Keeps one object if it is acceptable; answers whether it was.
    pub(crate) fn store_object(&self, object: &ContentObject) -> Result<bool> {
        if !acceptable(object) {
            return Ok(false);
        }
        self.sql().exec(
            "INSERT OR IGNORE INTO objects (hash, bytes) VALUES (?, ?)",
            &[Param::text(&object.hash), Param::text(&object.bytes)],
        )?;
        Ok(true)
    }

    pub fn put_objects(&self, objects: &[ContentObject]) -> Result<usize> {
        self.sql().transaction(|| {
            let mut accepted = 0;
            for object in objects {
                accepted += usize::from(self.store_object(object)?);
            }
            Ok(accepted)
        })
    }

    /// The objects among `hashes` held here, in `hashes` order.
    pub fn get_objects(&self, hashes: &[String]) -> Result<Vec<ContentObject>> {
        let mut found = Vec::new();
        for hash in hashes {
            let row = self.sql().row(
                "SELECT bytes FROM objects WHERE hash = ?",
                &[Param::text(hash)],
            )?;
            if let Some(row) = row {
                found.push(ContentObject {
                    hash: hash.clone(),
                    bytes: row.text("bytes")?.to_owned(),
                });
            }
        }
        Ok(found)
    }

    pub fn missing_objects(&self) -> Result<Vec<String>> {
        texts(&self.query(MISSING_OBJECTS, &[])?, "hash")
    }
}
