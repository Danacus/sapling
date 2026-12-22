//! Export and import. An export is the whole log, every library's rows as they
//! are held, with the objects they reference (`docs/sync.md`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use ts_rs::TS;

use crate::core::Core;
use crate::items::item_added;
use crate::materialize::LOG_ORDER;
use crate::objects::acceptable;
use crate::schema::DERIVED_TABLES;
use crate::sql::{texts, Error, Result};
use sapling_domain::cards::{CardId, Template};
use sapling_domain::events::{parse_envelope, CardReviewed, ItemDeleted, Payload, RawEvent};
use sapling_domain::objects::{object_refs, ContentObject};
use sapling_domain::types::{HistoryEntry, KnowledgeItem, Profile};

/// The envelope version written. v3 is the same without `objects`; v1 and v2
/// predate the log.
pub const EXPORT_VERSION: f64 = 4.0;

/// What `exportData` produces: the log in order, and the referenced objects held
/// here, hash to bytes.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExportEnvelope {
    pub version: f64,
    pub exported_at: f64,
    pub events: Vec<RawEvent>,
    #[ts(type = "Record<string, string>")]
    pub objects: BTreeMap<String, String>,
}

/// A v1/v2 export's item, with the history it carried.
#[derive(Deserialize)]
struct LegacyItem {
    #[serde(flatten)]
    item: KnowledgeItem,
    #[serde(default)]
    history: Vec<HistoryEntry>,
}

fn failed<T>(why: impl std::fmt::Display) -> Result<T> {
    Err(Error(format!("Import failed: {why}")))
}

/// A v4 file's objects; one that is not its name refuses the whole file.
fn exported_objects(objects: Option<&Value>) -> Result<Vec<ContentObject>> {
    let map = match objects {
        None => return Ok(Vec::new()),
        Some(Value::Object(map)) => map,
        Some(_) => return failed("malformed content objects."),
    };
    map.iter()
        .map(|(hash, bytes)| {
            let object = bytes.as_str().map(|bytes| ContentObject {
                hash: hash.clone(),
                bytes: bytes.to_owned(),
            });
            match object.filter(acceptable) {
                Some(object) => Ok(object),
                None => failed(format!(
                    "the content object {hash} does not match its name, so the file is damaged \
                     and nothing was imported."
                )),
            }
        })
        .collect()
}

impl Core {
    /// Empties the whole database, log included.
    pub fn reset_data(&self) -> Result<()> {
        self.drop_practice();
        self.sql().transaction(|| {
            for table in DERIVED_TABLES.iter().chain(&["events", "meta", "objects"]) {
                self.sql().exec(&format!("DELETE FROM {table}"), &[])?;
            }
            Ok(())
        })
    }

    /// An object not held here is left out: sync fetches it later.
    pub fn export_data(&self) -> Result<String> {
        let events = self.log_events(&format!("ORDER BY {LOG_ORDER}"), &[])?;
        let hashes: BTreeSet<String> = events
            .iter()
            .flat_map(|event| object_refs(event).objects)
            .collect();
        let objects = self.get_objects(&Vec::from_iter(hashes))?;
        let envelope = ExportEnvelope {
            version: EXPORT_VERSION,
            exported_at: self.now(),
            events,
            objects: objects.into_iter().map(|o| (o.hash, o.bytes)).collect(),
        };
        Ok(serde_json::to_string_pretty(&envelope)?)
    }

    /// A v3 or v4 file is merged into the log, all or nothing; a v1 or v2 one
    /// replaces the word list.
    pub fn import_data(&self, json: &str) -> Result<()> {
        let Ok(parsed) = serde_json::from_str::<Value>(json) else {
            return failed("the file is not valid JSON.");
        };
        let Some(file) = parsed.as_object() else {
            return failed("unexpected file contents.");
        };
        let version = file.get("version");
        match version.and_then(Value::as_f64) {
            Some(1.0 | 2.0) => self.import_legacy(file),
            Some(3.0) => self.import_log(file, Vec::new()),
            Some(4.0) => self.import_log(file, exported_objects(file.get("objects"))?),
            _ => failed(format!(
                "unsupported export version {}.",
                version.map_or_else(|| "undefined".to_owned(), Value::to_string)
            )),
        }
    }

    fn import_log(&self, file: &Map<String, Value>, objects: Vec<ContentObject>) -> Result<()> {
        let Some(events) = file.get("events").and_then(Value::as_array) else {
            return failed("missing event list.");
        };
        self.sql().transaction(|| {
            for object in &objects {
                self.store_object(object)?;
            }
            let m = self.materializer();
            for event in events.iter().filter_map(parse_envelope) {
                m.append(&event, None)?;
            }
            m.rebuild()
        })
    }

    fn import_legacy(&self, file: &Map<String, Value>) -> Result<()> {
        let Some(items) = file.get("items") else {
            return failed("missing item list.");
        };
        let items: Vec<LegacyItem> = match items {
            Value::Array(_) => serde_json::from_value(items.clone())?,
            _ => return failed("missing item list."),
        };
        let profile: Option<Profile> = match file.get("profile") {
            None | Some(Value::Null) => None,
            Some(profile @ Value::Object(_)) => Some(serde_json::from_value(profile.clone())?),
            Some(_) => return failed("malformed profile."),
        };

        let now = self.now();
        let held: Vec<String> = texts(&self.query("SELECT id FROM items", &[])?, "id")?;
        let mut facts: Vec<(f64, Payload)> = held
            .into_iter()
            .map(|item_id| (now, Payload::ItemDeleted(ItemDeleted { item_id })))
            .collect();
        for LegacyItem { item, history } in &items {
            facts.push((now, item_added(item)));
            let card = CardId::new(Template::Read, &item.id);
            facts.extend(history.iter().map(|entry| {
                let review = CardReviewed {
                    legacy: Some(true),
                    ..CardReviewed::of(&card, entry.grade, 0.0)
                };
                (entry.at, Payload::CardReviewed(review))
            }));
        }
        facts.extend(profile.map(|profile| (now, Payload::ProfileUpdated(profile))));
        self.commit_events(facts, || Ok(())).map(|_| ())
    }
}
