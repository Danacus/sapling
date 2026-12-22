//! A real core in memory as the store a use case reads and writes.

use std::cell::{Cell, RefCell};
use std::future::{ready, Future};
use std::rc::Rc;

use serde_json::{json, Value};

use sapling_db::Core;
use sapling_domain::Utc;
use sapling_store::rusqlite_sql::RusqliteSql;

use crate::{Store, StoreError, StoreResult};

pub const NOW: f64 = 1_710_000_000_000.0;

pub struct TestStore {
    core: Core,
    clock: Rc<Cell<f64>>,
    broken: RefCell<Option<(String, String)>>,
}

impl TestStore {
    pub fn new(target: &str) -> TestStore {
        let clock = Rc::new(Cell::new(NOW));
        let (now, next) = (Rc::clone(&clock), Cell::new(0));
        let core = Core::open(
            Box::new(RusqliteSql::in_memory().unwrap()),
            "dev",
            move || now.get(),
            move || {
                next.set(next.get() + 1);
                format!("id-{}", next.get())
            },
            Utc,
        )
        .unwrap();
        let store = TestStore {
            core,
            clock,
            broken: RefCell::default(),
        };
        store.core(
            "saveProfile",
            json!([{
                "nativeLanguage": "English", "targetLanguage": target, "level": "beginner",
                "interests": [], "model": "m", "createdAt": 1
            }]),
        );
        store
    }

    /// One core call, which must work.
    pub fn core(&self, method: &str, args: Value) -> Value {
        let args: Vec<Value> = serde_json::from_value(args).unwrap();
        sapling_protocol::dispatch(&self.core, method, &args)
            .unwrap()
            .unwrap_or_default()
    }

    /// Adds a word a millisecond after the last; answers its id.
    pub fn word(&self, term: &str, romanization: Option<&str>) -> String {
        self.clock.set(self.clock.get() + 1.0);
        self.core(
            "addWords",
            json!([[{ "term": term, "meaning": format!("meaning of {term}"), "romanization": romanization }]]),
        );
        let items = self.items();
        items.last().unwrap()["id"].as_str().unwrap().to_owned()
    }

    /// The library, oldest first.
    pub fn items(&self) -> Vec<Value> {
        let mut items: Vec<Value> =
            serde_json::from_value(self.core("getAllItems", json!([]))).unwrap();
        let at = |item: &Value| item["introducedAt"].as_f64().unwrap();
        items.sort_by(|a, b| at(a).total_cmp(&at(b)));
        items
    }

    pub fn terms(&self) -> Vec<String> {
        let term = |item: &Value| item["term"].as_str().unwrap().to_owned();
        self.items().iter().map(term).collect()
    }

    /// From now on `method` fails with `message`.
    pub fn break_method(&self, method: &str, message: &str) {
        *self.broken.borrow_mut() = Some((method.to_owned(), message.to_owned()));
    }
}

impl Store for TestStore {
    fn call(&self, method: &str, args: Value) -> impl Future<Output = StoreResult<Value>> {
        ready(match &*self.broken.borrow() {
            Some((broken, message)) if broken == method => Err(StoreError(message.clone())),
            _ => sapling_protocol::dispatch(&self.core, method, args.as_array().unwrap())
                .map(Option::unwrap_or_default)
                .map_err(|error| StoreError(error.0)),
        })
    }
}
