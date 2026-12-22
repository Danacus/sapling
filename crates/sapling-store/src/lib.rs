//! The native host: a SQLite file through [`rusqlite_sql`], the system clock
//! and time zone, and UUID v4.
//!
//! [`Core`] is `!Send`, so one thread owns it and every call is a closure
//! posted to it, served in arrival order. A database that will not open is kept
//! as a message ([`Database`]), for the window's boot-error screen. The device
//! id is a file beside the database, because it must outlive `resetData`.

#![forbid(unsafe_code)]

pub mod rusqlite_sql;
mod sync;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::thread::JoinHandle;
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::{Local, TimeZone};
use rusqlite::Connection;
use sapling_db::Core;
use sapling_domain::{LocalDay, Utc};

use crate::rusqlite_sql::RusqliteSql;
use uuid::Uuid;

/// The database, inside the app-data directory.
pub const DATABASE_FILE: &str = "sapling.db";

/// This installation's device id, beside it.
pub const DEVICE_ID_FILE: &str = "device-id";

const CLOSED: &str = "the database is closed";

/// The host's calendar: the operating system's time zone, formatted as
/// `src/lib/db/day.ts` formats it.
struct SystemZone;

impl LocalDay for SystemZone {
    fn local_day(&self, at: f64) -> String {
        // `new Date(at)` truncates towards zero before it does anything else.
        match Local.timestamp_millis_opt(at.trunc() as i64).single() {
            Some(local) => local.format("%Y-%m-%d").to_string(),
            // Only reachable for a timestamp outside chrono's range, which is
            // far outside JavaScript's. Answering something beats panicking.
            None => Utc.local_day(at),
        }
    }

    fn local_hour(&self, at: f64) -> f64 {
        let ms = at.trunc();
        match Local.timestamp_millis_opt(ms as i64).single() {
            // The zone's offset at this instant, so a half-hour zone's hours
            // start at :30 UTC as its clocks say they do.
            Some(local) => {
                let offset = f64::from(local.offset().local_minus_utc()) * 1000.0;
                ((ms + offset) / 3_600_000.0).floor() * 3_600_000.0 - offset
            }
            None => Utc.local_hour(at),
        }
    }
}

fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_millis() as f64)
        .unwrap_or(0.0)
}

fn io_error(what: &str, error: io::Error) -> String {
    format!("{what}: {error}")
}

/// Reads this installation's device id, minting and persisting one on first run.
fn device_id(dir: &Path) -> Result<String, String> {
    let path = dir.join(DEVICE_ID_FILE);
    if let Ok(stored) = fs::read_to_string(&path) {
        let stored = stored.trim();
        if !stored.is_empty() {
            return Ok(stored.to_owned());
        }
    }
    let minted = Uuid::new_v4().to_string();
    fs::write(&path, &minted).map_err(|e| io_error("could not write the device id", e))?;
    Ok(minted)
}

/// Opens the core over `dir/sapling.db`, creating the directory if it is new.
fn open_core(dir: &Path) -> Result<Core, String> {
    fs::create_dir_all(dir).map_err(|e| io_error("could not create the data directory", e))?;
    let device_id = device_id(dir)?;
    let connection = Connection::open(dir.join(DATABASE_FILE))
        .map_err(|e| format!("could not open the database: {e}"))?;
    let sql = RusqliteSql::new(connection);
    // WAL, so a reader never blocks the writer and a hard kill leaves a
    // recoverable file. It is a property of the file, set once and kept.
    sql.connection()
        .pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))
        .map_err(|e| format!("could not switch the database to WAL: {e}"))?;
    // Under WAL, NORMAL survives a crash and risks only the last transaction on
    // a power cut; FULL would fsync every commit while the window waits. A
    // property of the connection, so it is set on every open.
    sql.connection()
        .pragma_update(None, "synchronous", "NORMAL")
        .map_err(|e| format!("could not set the database to synchronous=NORMAL: {e}"))?;
    // `PRAGMA synchronous = ...` answers nothing, so unlike `journal_mode` the
    // value has to be read back to know it took. 1 is NORMAL.
    let synchronous: i32 = sql
        .connection()
        .pragma_query_value(None, "synchronous", |row| row.get(0))
        .map_err(|e| format!("could not read back the database's synchronous mode: {e}"))?;
    if synchronous != 1 {
        return Err(format!(
            "the database stayed at synchronous={synchronous}, not NORMAL"
        ));
    }
    Core::open(
        Box::new(sql),
        device_id,
        now,
        || Uuid::new_v4().to_string(),
        SystemZone,
    )
    .map_err(|e| e.0)
}

/// One unit of work for the thread that owns the core.
type Task = Box<dyn FnOnce(&Core) + Send>;

/// The core, addressable from any thread.
pub struct CoreHandle {
    tasks: Option<Sender<Task>>,
    thread: Option<JoinHandle<()>>,
}

impl CoreHandle {
    /// Opens the database under `dir`; the schema is applied, and the log
    /// replayed if stale, before this returns.
    pub fn open(dir: &Path) -> Result<CoreHandle, String> {
        let dir: PathBuf = dir.to_path_buf();
        let (tasks, incoming) = channel::<Task>();
        let (opened, outcome) = channel::<Result<(), String>>();

        let thread = std::thread::Builder::new()
            .name("sapling-core".to_owned())
            .spawn(move || {
                let core = match open_core(&dir) {
                    Ok(core) => {
                        let _ = opened.send(Ok(()));
                        core
                    }
                    Err(error) => {
                        let _ = opened.send(Err(error));
                        return;
                    }
                };
                // Ends when the last handle drops and the channel closes,
                // which is what closes the SQLite connection.
                while let Ok(task) = incoming.recv() {
                    task(&core);
                }
            })
            .map_err(|e| io_error("could not start the database thread", e))?;

        match outcome.recv() {
            Ok(Ok(())) => Ok(CoreHandle {
                tasks: Some(tasks),
                thread: Some(thread),
            }),
            Ok(Err(error)) => Err(error),
            Err(_) => Err("the database thread stopped before it opened".to_owned()),
        }
    }

    /// Runs one closure against the core, on the core's thread, and waits for
    /// its answer.
    pub fn run<T: Send + 'static>(
        &self,
        task: impl FnOnce(&Core) -> T + Send + 'static,
    ) -> Result<T, String> {
        let (reply, answer) = channel::<T>();
        let tasks = self.tasks.as_ref().ok_or_else(|| CLOSED.to_owned())?;
        tasks
            .send(Box::new(move |core| {
                let _ = reply.send(task(core));
            }))
            .map_err(|_| CLOSED.to_owned())?;
        answer.recv().map_err(|_| CLOSED.to_owned())
    }
}

impl Drop for CoreHandle {
    fn drop(&mut self) {
        // Closing the channel is what ends the loop; joining is what makes
        // "the file is closed" true by the time this returns.
        self.tasks.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What a host manages: the core, or the reason it could not be opened.
pub struct Database(Result<CoreHandle, String>);

impl Database {
    /// Opens the database under `dir`; a failure is kept, not returned.
    pub fn open(dir: &Path) -> Database {
        Database(
            CoreHandle::open(dir)
                .map_err(|error| format!("The database could not be opened: {error}")),
        )
    }

    /// The core, or the message every call answers when there is none.
    pub fn core(&self) -> Result<&CoreHandle, String> {
        self.0.as_ref().map_err(Clone::clone)
    }

    /// Why the database is not open — `None` when it is.
    pub fn error(&self) -> Option<&str> {
        self.0.as_ref().err().map(String::as_str)
    }
}
