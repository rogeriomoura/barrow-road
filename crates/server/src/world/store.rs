//! The save database, `barrow.db` in the saves directory.
//!
//! One thread owns the connection. The world thread hands it rows to write
//! and asks it for saves, and never waits for the disk itself.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, ErrorCode, OpenFlags, OptionalExtension, TransactionBehavior};
use serde_json::Value;

use crate::world::saves::SaveFile;

const DATABASE: &str = "barrow.db";
const LOCK: &str = "barrow.lock";
const LOCK_NOTE: &str =
    "barrow.db was made beside this file. While this file is here, a missing barrow.db is an\n\
     error rather than a fresh start. A running server also holds a lock on it.\n";
const SCHEMA: i64 = 1;
const TABLES: &str = "
    CREATE TABLE players (
        name TEXT PRIMARY KEY NOT NULL,
        password_hash TEXT NOT NULL,
        body TEXT NOT NULL,
        total_xp INTEGER NOT NULL,
        made_at INTEGER NOT NULL,
        saved_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX players_any_case ON players (name COLLATE NOCASE);
    CREATE TABLE audit (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        at INTEGER NOT NULL,
        kind TEXT NOT NULL,
        who TEXT NOT NULL,
        other TEXT,
        detail TEXT NOT NULL
    ) STRICT;
";

const BUSY_WAIT: Duration = Duration::from_millis(250);
const RETRY: Duration = Duration::from_millis(250);
const COMPLAIN_EVERY: Duration = Duration::from_secs(30);
/// How long a stopping server keeps trying a database that refuses writes.
const LAST_TRIES: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });

const SHUT: &str = "The saves cannot be opened right now, so nobody can join. Try again soon.";
const SPOILED: &str = "Your save could not be read, so you were kept out and nothing was changed. \
     Tell whoever runs this server.";
const SEVERAL: &str = "More than one save has that name. Type its capitals as you first did.";

/// One player's save as the database holds it. The hash has its own column,
/// so the body can be shown or exported as it is.
#[derive(Clone, PartialEq)]
pub(crate) struct Row {
    pub(crate) name: String,
    pub(crate) hash: String,
    pub(crate) body: String,
    pub(crate) total_xp: u64,
}

pub(crate) struct Note {
    pub(crate) kind: &'static str,
    pub(crate) who: String,
    pub(crate) other: Option<String>,
    pub(crate) detail: String,
}

/// Rows that reach the disk together, with their audit line, or not at all.
pub(crate) struct Job {
    pub(crate) rows: Vec<Arc<Row>>,
    pub(crate) note: Option<Note>,
}

pub(crate) struct Kept {
    pub(crate) name: String,
    pub(crate) save: SaveFile,
}

/// `Ok(None)` means that nobody has ever saved under the name. Anything that
/// went wrong is an `Err` to show the player, who must then not be let in.
pub(crate) type Found = Result<Option<Kept>, String>;

enum Order {
    Write(Job),
    Load { name: String, reply: Sender<Found> },
}

pub(crate) struct Store {
    orders: Option<Sender<Order>>,
    thread: Option<JoinHandle<()>>,
}

impl Store {
    pub(crate) fn open(dir: &Path) -> Self {
        let (orders, inbox) = mpsc::channel();
        let keeper = Keeper {
            disk: Disk {
                dir: dir.to_path_buf(),
                lock: None,
                conn: None,
            },
            backlog: VecDeque::new(),
            complained: None,
        };
        let thread = thread::Builder::new()
            .name("saves".into())
            .spawn(move || keeper.run(inbox))
            .expect("spawn saves thread");
        Self {
            orders: Some(orders),
            thread: Some(thread),
        }
    }

    pub(crate) fn write(&self, job: Job) {
        if self.send(Order::Write(job)).is_err() {
            eprintln!("the saves thread is gone; a save was lost");
        }
    }

    /// Asks for a save. It counts every write handed over before it, whether
    /// or not that write has reached the disk.
    pub(crate) fn load(&self, name: &str) -> Receiver<Found> {
        let (reply, found) = mpsc::channel();
        let name = name.to_string();
        let _ = self.send(Order::Load { name, reply });
        found
    }

    fn send(&self, order: Order) -> Result<(), ()> {
        let orders = self.orders.as_ref().ok_or(())?;
        orders.send(order).map_err(|_| ())
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        self.orders.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What a load gives when the saves thread itself has stopped.
pub(crate) fn unanswered() -> Found {
    Err(SHUT.into())
}

struct Keeper {
    disk: Disk,
    backlog: VecDeque<Job>,
    complained: Option<Instant>,
}

impl Keeper {
    fn run(mut self, orders: Receiver<Order>) {
        if let Err(err) = self.disk.open() {
            self.complain(&err);
        }
        loop {
            if self.backlog.is_empty() {
                match orders.recv() {
                    Ok(order) => self.take(order),
                    Err(_) => return,
                }
            }
            while let Ok(order) = orders.try_recv() {
                self.take(order);
            }
            if self.write_next() {
                continue;
            }
            match orders.recv_timeout(RETRY) {
                Ok(order) => self.take(order),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        self.finish();
    }

    fn take(&mut self, order: Order) {
        match order {
            Order::Write(job) => self.queue(job),
            Order::Load { name, reply } => {
                let _ = reply.send(self.load(&name));
            }
        }
    }

    /// A later save of one player replaces an earlier one still waiting, so
    /// a long outage holds one save per player. A job that ties players
    /// together is never changed or overtaken.
    fn queue(&mut self, job: Job) {
        if let ([row], None) = (job.rows.as_slice(), &job.note) {
            let last = self
                .backlog
                .iter_mut()
                .rfind(|job| job.rows.iter().any(|waiting| waiting.name == row.name));
            if let Some(waiting) = last {
                if waiting.note.is_none() && waiting.rows.len() == 1 {
                    *waiting = job;
                    return;
                }
            }
        }
        self.backlog.push_back(job);
    }

    /// True unless a write is waiting and failed.
    fn write_next(&mut self) -> bool {
        let Some(job) = self.backlog.front() else {
            return true;
        };
        match self.disk.write(job) {
            Ok(()) => {
                self.backlog.pop_front();
                if self.complained.take().is_some() {
                    eprintln!("saves are being written again");
                }
                true
            }
            Err(err) => {
                self.complain(&err);
                false
            }
        }
    }

    fn complain(&mut self, err: &str) {
        let due = self
            .complained
            .is_none_or(|last| last.elapsed() >= COMPLAIN_EVERY);
        if due {
            eprintln!("saves: {err} ({} waiting)", self.backlog.len());
            self.complained = Some(Instant::now());
        }
    }

    fn finish(mut self) {
        let deadline = Instant::now() + LAST_TRIES;
        while !self.backlog.is_empty() {
            if self.write_next() {
                continue;
            }
            if Instant::now() >= deadline {
                self.rescue();
                return;
            }
            thread::sleep(RETRY);
        }
    }

    /// The database never took these, so leave them where a person can find
    /// them rather than drop them.
    fn rescue(&self) {
        let latest: BTreeMap<&str, &Row> = self
            .backlog
            .iter()
            .flat_map(|job| &job.rows)
            .map(|row| (row.name.as_str(), row.as_ref()))
            .collect();
        let dir = self.disk.dir.join("rescue");
        for (name, row) in latest {
            let path = dir.join(format!("{name}-{}.json", now()));
            let kept = fs::create_dir_all(&dir)
                .map_err(|err| err.to_string())
                .and_then(|()| readable(&row.body))
                .and_then(|text| fs::write(&path, text).map_err(|err| err.to_string()));
            match kept {
                Ok(()) => eprintln!("{name} is not in the database; see {}", path.display()),
                Err(err) => eprintln!("{name} was lost: {err}"),
            }
        }
    }

    fn waiting(&self, name: &str) -> Option<&Row> {
        self.backlog
            .iter()
            .rev()
            .flat_map(|job| &job.rows)
            .find(|row| row.name == name)
            .map(|row| row.as_ref())
    }

    fn load(&mut self, name: &str) -> Found {
        self.find(name).map_err(|trouble| {
            let (shown, reason) = match trouble {
                Trouble::Shut(reason) => (SHUT, reason),
                Trouble::Spoiled(reason) => (SPOILED, reason),
                Trouble::Several => (SEVERAL, "several saves differ only in capitals".into()),
            };
            eprintln!("{name} was not let in: {reason}");
            shown.to_string()
        })
    }

    fn find(&mut self, name: &str) -> Result<Option<Kept>, Trouble> {
        if let Some(row) = self.waiting(name) {
            return unpack(row).map(Some);
        }
        let mut names: BTreeSet<String> = self
            .backlog
            .iter()
            .flat_map(|job| &job.rows)
            .filter(|row| row.name.eq_ignore_ascii_case(name))
            .map(|row| row.name.clone())
            .collect();
        let dir = self.disk.dir.clone();
        let conn = self.disk.open().map_err(Trouble::Shut)?;
        names.extend(names_like(conn, name)?);
        let Some(name) = choose(names, &dir, name)? else {
            return Ok(None);
        };
        if let Some(row) = self.waiting(&name) {
            return unpack(row).map(Some);
        }
        let conn = self.disk.open().map_err(Trouble::Shut)?;
        if let Some(row) = read_row(conn, &name)? {
            return unpack(&row).map(Some);
        }
        let row = Arc::new(read_json(&dir, &name)?);
        let kept = unpack(&row)?;
        let note = Note {
            kind: "import",
            who: name.clone(),
            other: None,
            detail: format!("{name}.json"),
        };
        self.disk
            .write(&Job {
                rows: vec![row],
                note: Some(note),
            })
            .map_err(Trouble::Shut)?;
        println!("{name}.json is now in the database");
        Ok(Some(kept))
    }
}

enum Trouble {
    Shut(String),
    Spoiled(String),
    Several,
}

impl From<rusqlite::Error> for Trouble {
    fn from(err: rusqlite::Error) -> Self {
        Self::Shut(err.to_string())
    }
}

struct Disk {
    dir: PathBuf,
    lock: Option<File>,
    conn: Option<Connection>,
}

impl Disk {
    fn open(&mut self) -> Result<&mut Connection, String> {
        let conn = match self.conn.take() {
            Some(conn) => conn,
            None => self.connect()?,
        };
        Ok(self.conn.insert(conn))
    }

    fn connect(&mut self) -> Result<Connection, String> {
        fs::create_dir_all(&self.dir).map_err(|err| format!("{}: {err}", self.dir.display()))?;
        let mut lock = match self.lock.take() {
            Some(lock) => lock,
            None => take_lock(&self.dir)?,
        };
        let opened = open_database(&self.dir.join(DATABASE), &mut lock);
        self.lock = Some(lock);
        opened
    }

    fn write(&mut self, job: &Job) -> Result<(), String> {
        let wrote = write_job(self.open()?, job);
        wrote.map_err(|err| {
            if err.sqlite_error_code() != Some(ErrorCode::DatabaseBusy) {
                self.conn = None;
            }
            format!("could not write to {DATABASE}: {err}")
        })
    }
}

fn take_lock(dir: &Path) -> Result<File, String> {
    let path = dir.join(LOCK);
    let failed = |err: io::Error| format!("{}: {err}", path.display());
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(failed)?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(format!(
            "another server is using the saves in {}",
            dir.display()
        )),
        Err(TryLockError::Error(err)) => Err(failed(err)),
    }
}

/// `lock` has text in it once a database was made here. SQLite would quietly
/// make a new one in place of one that went missing, and every player would
/// start again from nothing or from an old JSON file.
fn open_database(path: &Path, lock: &mut File) -> Result<Connection, String> {
    let failed = |err: rusqlite::Error| format!("could not open {}: {err}", path.display());
    let made = lock.metadata().map_err(|err| err.to_string())?.len() > 0;
    if made && !path.exists() {
        return Err(format!(
            "{} is missing. Put it back, or delete {LOCK} to start again from the JSON saves",
            path.display()
        ));
    }
    let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    if !made {
        flags |= OpenFlags::SQLITE_OPEN_CREATE;
    }
    let mut conn = Connection::open_with_flags(path, flags).map_err(failed)?;
    conn.busy_timeout(BUSY_WAIT).map_err(failed)?;
    let version = known_version(&conn, path)?;
    if version == 0 {
        let blank: bool = conn
            .query_row("SELECT count(*) = 0 FROM sqlite_schema", [], |row| {
                row.get(0)
            })
            .map_err(failed)?;
        if made || !blank {
            return Err(format!("{} is not a save database", path.display()));
        }
        make_tables(&mut conn).map_err(failed)?;
    }
    if !made {
        lock.write_all(LOCK_NOTE.as_bytes())
            .and_then(|()| lock.sync_all())
            .map_err(|err| format!("could not write {LOCK}: {err}"))?;
    }
    conn.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))
        .map_err(failed)?;
    conn.pragma_update(None, "synchronous", "FULL")
        .map_err(failed)?;
    // On macOS a plain fsync stops at the drive's own cache.
    conn.pragma_update(None, "fullfsync", true)
        .map_err(failed)?;
    Ok(conn)
}

fn known_version(conn: &Connection, path: &Path) -> Result<i64, String> {
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|err| format!("could not open {}: {err}", path.display()))?;
    if version > SCHEMA {
        return Err(format!(
            "{} is from a newer server (version {version}, this one knows {SCHEMA})",
            path.display()
        ));
    }
    Ok(version)
}

fn make_tables(conn: &mut Connection) -> rusqlite::Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute_batch(TABLES)?;
    tx.pragma_update(None, "user_version", SCHEMA)?;
    tx.commit()
}

fn write_job(conn: &mut Connection, job: &Job) -> rusqlite::Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let at = now();
    for row in &job.rows {
        tx.execute(
            "INSERT INTO players (name, password_hash, body, total_xp, made_at, saved_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)
             ON CONFLICT (name) DO UPDATE SET
                 password_hash = excluded.password_hash,
                 body = excluded.body,
                 total_xp = excluded.total_xp,
                 saved_at = excluded.saved_at",
            params![row.name, row.hash, row.body, row.total_xp as i64, at],
        )?;
    }
    if let Some(note) = &job.note {
        tx.execute(
            "INSERT INTO audit (at, kind, who, other, detail) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![at, note.kind, note.who, note.other, note.detail],
        )?;
    }
    tx.commit()
}

fn read_row(conn: &Connection, name: &str) -> rusqlite::Result<Option<Row>> {
    conn.query_row(
        "SELECT name, password_hash, body, total_xp FROM players WHERE name = ?1",
        [name],
        |row| {
            Ok(Row {
                name: row.get(0)?,
                hash: row.get(1)?,
                body: row.get(2)?,
                total_xp: row.get::<_, i64>(3)? as u64,
            })
        },
    )
    .optional()
}

fn names_like(conn: &Connection, name: &str) -> rusqlite::Result<Vec<String>> {
    conn.prepare("SELECT name FROM players WHERE name = ?1 COLLATE NOCASE")?
        .query_map([name], |row| row.get(0))?
        .collect()
}

/// `ada` reaches the save of `Ada`, as it did when a file system that ignores
/// capitals held the saves. Two old files that differ only in capitals stay
/// two players, each reached by its exact name.
fn choose(mut names: BTreeSet<String>, dir: &Path, name: &str) -> Result<Option<String>, Trouble> {
    if names.contains(name) {
        return Ok(Some(name.to_string()));
    }
    let unlisted = |err: io::Error| Trouble::Shut(format!("{}: {err}", dir.display()));
    for entry in fs::read_dir(dir).map_err(unlisted)? {
        let path = entry.map_err(unlisted)?.path();
        if path.extension().is_none_or(|ext| ext != "json") {
            continue;
        }
        if let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) {
            if stem.eq_ignore_ascii_case(name) {
                names.insert(stem.to_string());
            }
        }
    }
    if names.contains(name) {
        return Ok(Some(name.to_string()));
    }
    if names.len() > 1 {
        return Err(Trouble::Several);
    }
    Ok(names.pop_first())
}

/// Reads an old save as it stands. Its fields go into the body untouched, but
/// for the hash, so nothing this build does not know about is dropped.
fn read_json(dir: &Path, name: &str) -> Result<Row, Trouble> {
    let path = dir.join(format!("{name}.json"));
    let spoiled = |reason: String| Trouble::Spoiled(format!("{}: {reason}", path.display()));
    let unclear = |err: serde_json::Error| {
        spoiled(format!(
            "bad at line {} column {}",
            err.line(),
            err.column()
        ))
    };
    let text = fs::read_to_string(&path).map_err(|err| spoiled(err.to_string()))?;
    let save: SaveFile = serde_json::from_str(&text).map_err(unclear)?;
    let mut body: Value = serde_json::from_str(&text).map_err(unclear)?;
    if let Some(fields) = body.as_object_mut() {
        fields.remove("password_hash");
    }
    Ok(Row {
        name: name.to_string(),
        total_xp: total_xp(&save.skills),
        hash: save.password_hash,
        body: body.to_string(),
    })
}

fn unpack(row: &Row) -> Result<Kept, Trouble> {
    let spoiled = |reason: String| Trouble::Spoiled(format!("the save of {}: {reason}", row.name));
    let mut save: SaveFile =
        serde_json::from_str(&row.body).map_err(|err| spoiled(err.to_string()))?;
    if !matches!(save.v, 1 | 2) {
        return Err(spoiled(format!("version {} is not known here", save.v)));
    }
    save.password_hash.clone_from(&row.hash);
    Ok(Kept {
        name: row.name.clone(),
        save,
    })
}

pub(crate) fn total_xp(skills: &[u32]) -> u64 {
    skills.iter().copied().map(u64::from).sum()
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64)
}

fn readable(body: &str) -> Result<String, String> {
    let body: Value = serde_json::from_str(body).map_err(|err| err.to_string())?;
    serde_json::to_string_pretty(&body).map_err(|err| err.to_string())
}

/// A player's save as indented JSON, without the password hash. It only
/// reads, and works while a server is running.
pub(crate) fn export(dir: &Path, name: &str) -> Result<String, String> {
    find_export(dir, name).map_err(|trouble| match trouble {
        Trouble::Shut(reason) | Trouble::Spoiled(reason) => reason,
        Trouble::Several => SEVERAL.into(),
    })
}

fn find_export(dir: &Path, name: &str) -> Result<String, Trouble> {
    let path = dir.join(DATABASE);
    let conn = if path.exists() {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(&path, flags)?;
        conn.busy_timeout(BUSY_WAIT)?;
        known_version(&conn, &path).map_err(Trouble::Shut)?;
        Some(conn)
    } else {
        None
    };
    let names = match &conn {
        Some(conn) => names_like(conn, name)?,
        None => Vec::new(),
    };
    let missing = || Trouble::Shut(format!("nobody called {name} has a save"));
    let name = choose(names.into_iter().collect(), dir, name)?.ok_or_else(missing)?;
    let kept = match &conn {
        Some(conn) => read_row(conn, &name)?,
        None => None,
    };
    let row = match kept {
        Some(row) => row,
        None => read_json(dir, &name)?,
    };
    readable(&row.body).map_err(Trouble::Spoiled)
}
