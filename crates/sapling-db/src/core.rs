//! The backend over SQLite. Every write is an event: a method commits facts and
//! the materializer derives the rows, each method in one transaction. The
//! `Backend` methods live beside their area, as `impl Core` blocks.

use std::cell::{RefCell, RefMut};

use crate::materialize::{open_schema, Materializer};
use crate::meta::active_profile_id;
use crate::practice::Practice;
use crate::sql::{Param, Result, Row, Sql};
use sapling_domain::day::LocalDay;
use sapling_domain::events::{Payload, SyncEvent};

/// The backend over an open, schema-applied database. The host lends the device
/// id, the clock, the ids and the calendar.
pub struct Core {
    sql: Box<dyn Sql>,
    device_id: String,
    clock: Box<dyn Fn() -> f64>,
    ids: Box<dyn Fn() -> String>,
    day: Box<dyn LocalDay>,
    /// In memory only: a new process starts practice afresh.
    practice: RefCell<Practice>,
}

impl Core {
    /// Wraps a database whose schema is already applied.
    pub fn new(
        sql: Box<dyn Sql>,
        device_id: impl Into<String>,
        clock: impl Fn() -> f64 + 'static,
        ids: impl Fn() -> String + 'static,
        day: impl LocalDay + 'static,
    ) -> Core {
        Core {
            sql,
            device_id: device_id.into(),
            clock: Box::new(clock),
            ids: Box::new(ids),
            day: Box::new(day),
            practice: RefCell::default(),
        }
    }

    /// Applies the schema, replaying the log if the read tables are stale.
    pub fn open(
        sql: Box<dyn Sql>,
        device_id: impl Into<String>,
        clock: impl Fn() -> f64 + 'static,
        ids: impl Fn() -> String + 'static,
        day: impl LocalDay + 'static,
    ) -> Result<Core> {
        open_schema(&*sql)?;
        Ok(Core::new(sql, device_id, clock, ids, day))
    }

    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    pub(crate) fn sql(&self) -> &dyn Sql {
        &*self.sql
    }

    pub(crate) fn day(&self) -> &dyn LocalDay {
        &*self.day
    }

    pub(crate) fn now(&self) -> f64 {
        (self.clock)()
    }

    pub(crate) fn today(&self) -> String {
        self.day.local_day(self.now())
    }

    pub(crate) fn new_id(&self) -> String {
        (self.ids)()
    }

    pub(crate) fn practice(&self) -> RefMut<'_, Practice> {
        self.practice.borrow_mut()
    }

    pub(crate) fn materializer(&self) -> Materializer<'_> {
        Materializer::new(self.sql())
    }

    /// Appends one local fact and materialises it.
    pub fn commit(&self, fact: Payload) -> Result<()> {
        self.commit_all(vec![fact])
    }

    /// Appends the facts of one action and materialises them.
    pub fn commit_all(&self, facts: Vec<Payload>) -> Result<()> {
        self.commit_with(facts, || Ok(()))
    }

    /// [`Core::commit_all`] with `before` run first in the same transaction, for
    /// a write that is not an event but must land with one.
    pub(crate) fn commit_with(
        &self,
        facts: Vec<Payload>,
        before: impl FnOnce() -> Result<()>,
    ) -> Result<()> {
        let at = self.now();
        let facts = facts.into_iter().map(|fact| (at, fact)).collect();
        self.commit_events(facts, before).map(|_| ())
    }

    /// Facts, each with its own `at`; answers the ids their events got.
    pub(crate) fn commit_events(
        &self,
        facts: Vec<(f64, Payload)>,
        before: impl FnOnce() -> Result<()>,
    ) -> Result<Vec<String>> {
        if facts.is_empty() {
            return Ok(Vec::new());
        }
        self.sql().transaction(|| {
            before()?;
            let profile_id = active_profile_id(self.sql())?;
            let m = self.materializer();
            let mut ids = Vec::with_capacity(facts.len());
            for (at, payload) in facts {
                let event = SyncEvent {
                    id: self.new_id(),
                    kind: payload.kind(),
                    at,
                    device: self.device_id.clone(),
                    profile_id: profile_id.clone(),
                    payload,
                };
                m.ingest(&event)?;
                ids.push(event.id);
            }
            m.settle()?;
            Ok(ids)
        })
    }

    /// A raw read, for tests that inspect a table the protocol does not expose.
    pub fn query(&self, sql: &str, params: &[Param]) -> Result<Vec<Row>> {
        self.sql.query(sql, params)
    }
}
