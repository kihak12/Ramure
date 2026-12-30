//! Host book, the certificates trusted with it and the instances of GitLab, in a SQLite file in the
//! configuration folder of Ramure.
//! No secret is stored in it: neither a password, nor a passphrase, nor a token.

use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use ramure_domain::forge::model::connection::Instance;
use ramure_domain::forge::ports::secondary::ForgeBook;
use ramure_domain::hosts::model::host::{Host, Tunnel};
use ramure_domain::hosts::ports::secondary::{HostBook, TrustedCertificates};
use rusqlite::{Connection, params};

/// Version of the schema, kept in `PRAGMA user_version`. 2: the tunnels of each host. 3: the
/// protocol of each host, SSH or FTP, and the encryption of FTP.
const SCHEMA_VERSION: i32 = 3;

/// Every row carries a unique identifier, a modification date and a deletion marker: a future
/// synchronization between machines will rely on them without changing the schema.
/// `sftp_remote_dir` holds the default folder of a host; `sftp_local_dir` is for a later
/// milestone. A book written by an earlier version is brought up to
/// date by `migrate`.
const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS hosts (
    id              TEXT PRIMARY KEY,
    alias           TEXT NOT NULL,
    hostname        TEXT NOT NULL,
    port            INTEGER NOT NULL DEFAULT 22,
    user            TEXT NOT NULL DEFAULT '',
    auth            TEXT NOT NULL DEFAULT 'auto',
    key_path        TEXT NOT NULL DEFAULT '',
    grp             TEXT NOT NULL DEFAULT '',
    tags            TEXT NOT NULL DEFAULT '',
    color           TEXT NOT NULL DEFAULT '',
    startup_command TEXT NOT NULL DEFAULT '',
    sftp_remote_dir TEXT NOT NULL DEFAULT '',
    sftp_local_dir  TEXT NOT NULL DEFAULT '',
    log_sessions    INTEGER NOT NULL DEFAULT 0,
    proxy_jump      INTEGER NOT NULL DEFAULT 0,
    tunnels         TEXT NOT NULL DEFAULT '[]',
    protocol        TEXT NOT NULL DEFAULT 'ssh',
    ftp_encryption  TEXT NOT NULL DEFAULT 'explicit',
    updated_at      INTEGER NOT NULL,
    deleted         INTEGER NOT NULL DEFAULT 0
);
-- The certificates the user trusted for good, though this machine could not verify them
-- (guidelines, 9.24), by `address:port`: the counterpart of `known_hosts`.
CREATE TABLE IF NOT EXISTS certificates (
    address         TEXT PRIMARY KEY,
    fingerprint     TEXT NOT NULL,
    updated_at      INTEGER NOT NULL
);
-- The instances of GitLab that are connected (guidelines, 9.18), by web address. Their tokens are in
-- the keyring of this machine: a row means nothing on another one, and goes when it is disconnected.
CREATE TABLE IF NOT EXISTS forges (
    address         TEXT PRIMARY KEY,
    username        TEXT NOT NULL,
    name            TEXT NOT NULL,
    version         TEXT NOT NULL,
    updated_at      INTEGER NOT NULL
);
";

/// The key of a trusted certificate: the address of the server, as typed, and its port.
fn certificate_address(host: &str, port: u16) -> String {
    format!("{}:{port}", host.trim().to_lowercase())
}

/// The date of a certificate or of an instance, which nothing reads yet. That of a host comes from
/// the domain.
fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn db(e: rusqlite::Error) -> String {
    format!("host book: {e}")
}

/// The tunnels of a row. A value that cannot be read gives none, rather than a host book that
/// cannot be opened: only Ramure writes it.
fn read_tunnels(json: &str) -> Vec<Tunnel> {
    serde_json::from_str(json).unwrap_or_else(|e| {
        log::warn!("host book: tunnels not read: {e}");
        Vec::new()
    })
}

/// Brings a host book written by an earlier version of Ramure up to `SCHEMA_VERSION`, keeping its
/// rows. A book written by a later version is left as it is.
fn migrate(conn: &Connection) -> Result<(), String> {
    let version: i32 = conn.pragma_query_value(None, "user_version", |row| row.get(0)).map_err(db)?;
    if version >= SCHEMA_VERSION {
        return Ok(());
    }
    // A book created just now already has the columns.
    let has = |column: &str| -> Result<bool, String> {
        conn.query_row("SELECT count(*) > 0 FROM pragma_table_info('hosts') WHERE name = ?1", [column], |row| row.get(0))
            .map_err(db)
    };
    let mut steps = String::new();
    // 1 to 2: the tunnels of each host.
    if !has("tunnels")? {
        steps.push_str("ALTER TABLE hosts ADD COLUMN tunnels TEXT NOT NULL DEFAULT '[]';");
    }
    // 2 to 3: the protocol, and the encryption of FTP.
    if !has("protocol")? {
        steps.push_str("ALTER TABLE hosts ADD COLUMN protocol TEXT NOT NULL DEFAULT 'ssh';");
    }
    if !has("ftp_encryption")? {
        steps.push_str("ALTER TABLE hosts ADD COLUMN ftp_encryption TEXT NOT NULL DEFAULT 'explicit';");
    }
    conn.execute_batch(&format!("BEGIN; {steps} PRAGMA user_version = {SCHEMA_VERSION}; COMMIT;"))
        .map_err(db)
}

pub struct Store(Mutex<Connection>);

impl Store {
    fn init(conn: Connection) -> Result<Self, String> {
        conn.execute_batch(SCHEMA).map_err(db)?;
        migrate(&conn)?;
        Ok(Store(Mutex::new(conn)))
    }

    pub fn open(path: &Path) -> Result<Self, String> {
        Self::init(Connection::open(path).map_err(db)?)
    }

    /// Database in memory: for the tests, and as a fallback if the file cannot be opened.
    pub fn in_memory() -> Result<Self, String> {
        Self::init(Connection::open_in_memory().map_err(db)?)
    }

    fn conn(&self) -> Result<std::sync::MutexGuard<'_, Connection>, String> {
        self.0.lock().map_err(|_| "The host book is unavailable. Restart Ramure.".to_string())
    }
}

impl HostBook for Store {
    fn list(&self) -> Result<Vec<Host>, String> {
        let conn = self.conn()?;
        let mut statement = conn
            .prepare(
                "SELECT id, alias, hostname, port, user, auth, key_path, grp, tags, color,
                        startup_command, proxy_jump, updated_at, log_sessions, tunnels, sftp_remote_dir,
                        protocol, ftp_encryption
                 FROM hosts WHERE deleted = 0
                 ORDER BY grp COLLATE NOCASE, alias COLLATE NOCASE",
            )
            .map_err(db)?;
        let rows = statement
            .query_map([], |row| {
                let tags: String = row.get(8)?;
                let tunnels: String = row.get(14)?;
                Ok(Host {
                    id: row.get(0)?,
                    alias: row.get(1)?,
                    hostname: row.get(2)?,
                    port: row.get(3)?,
                    user: row.get(4)?,
                    auth: row.get(5)?,
                    key_path: row.get(6)?,
                    group: row.get(7)?,
                    tags: tags.split(',').map(str::trim).filter(|t| !t.is_empty()).map(str::to_string).collect(),
                    color: row.get(9)?,
                    startup_command: row.get(10)?,
                    proxy_jump: row.get(11)?,
                    updated_at: row.get(12)?,
                    log_sessions: row.get(13)?,
                    tunnels: read_tunnels(&tunnels),
                    default_folder: row.get(15)?,
                    protocol: row.get(16)?,
                    encryption: row.get(17)?,
                })
            })
            .map_err(db)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db)
    }

    fn write(&self, host: &Host) -> Result<(), String> {
        let tunnels = serde_json::to_string(&host.tunnels).map_err(|e| format!("host book: {e}"))?;
        self.conn()?
            .execute(
                "INSERT INTO hosts (id, alias, hostname, port, user, auth, key_path, grp, tags, color,
                                    startup_command, proxy_jump, updated_at, log_sessions, tunnels, sftp_remote_dir,
                                    protocol, ftp_encryption, deleted)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, 0)
                 ON CONFLICT(id) DO UPDATE SET
                    alias = ?2, hostname = ?3, port = ?4, user = ?5, auth = ?6, key_path = ?7, grp = ?8,
                    tags = ?9, color = ?10, startup_command = ?11, proxy_jump = ?12, updated_at = ?13,
                    log_sessions = ?14, tunnels = ?15, sftp_remote_dir = ?16, protocol = ?17,
                    ftp_encryption = ?18, deleted = 0",
                params![
                    host.id,
                    host.alias,
                    host.hostname,
                    host.port,
                    host.user,
                    host.auth,
                    host.key_path,
                    host.group,
                    host.tags.join(","),
                    host.color,
                    host.startup_command,
                    host.proxy_jump,
                    host.updated_at,
                    host.log_sessions,
                    tunnels,
                    host.default_folder,
                    host.protocol,
                    host.encryption,
                ],
            )
            .map(drop)
            .map_err(db)
    }

    /// Marks the host as deleted: the row stays, so that a synchronization knows it.
    fn delete(&self, id: &str, at: i64) -> Result<(), String> {
        self.conn()?
            .execute("UPDATE hosts SET deleted = 1, updated_at = ?2 WHERE id = ?1", params![id, at])
            .map_err(db)?;
        Ok(())
    }
}

impl TrustedCertificates for Store {
    fn trusted(&self, host: &str, port: u16) -> Option<String> {
        self.conn()
            .ok()?
            .query_row("SELECT fingerprint FROM certificates WHERE address = ?1", [certificate_address(host, port)], |row| row.get(0))
            .ok()
    }

    fn trust(&self, host: &str, port: u16, fingerprint: &str) -> Result<(), String> {
        self.conn()?
            .execute(
                "INSERT INTO certificates (address, fingerprint, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(address) DO UPDATE SET fingerprint = ?2, updated_at = ?3",
                params![certificate_address(host, port), fingerprint, now()],
            )
            .map(drop)
            .map_err(db)
    }

    fn forget(&self, host: &str, port: u16) -> Result<(), String> {
        self.conn()?
            .execute("DELETE FROM certificates WHERE address = ?1", [certificate_address(host, port)])
            .map(drop)
            .map_err(db)
    }
}

impl ForgeBook for Store {
    fn instances(&self) -> Result<Vec<Instance>, String> {
        let conn = self.conn()?;
        let mut statement = conn.prepare("SELECT address, username, name, version FROM forges ORDER BY address").map_err(db)?;
        let rows = statement
            .query_map([], |row| Ok(Instance { address: row.get(0)?, username: row.get(1)?, name: row.get(2)?, version: row.get(3)? }))
            .map_err(db)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(db)
    }

    fn write(&self, instance: &Instance) -> Result<(), String> {
        self.conn()?
            .execute(
                "INSERT INTO forges (address, username, name, version, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(address) DO UPDATE SET username = ?2, name = ?3, version = ?4, updated_at = ?5",
                params![instance.address, instance.username, instance.name, instance.version, now()],
            )
            .map(drop)
            .map_err(db)
    }

    fn remove(&self, address: &str) -> Result<(), String> {
        self.conn()?.execute("DELETE FROM forges WHERE address = ?1", [address]).map(drop).map_err(db)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secondary::system::System;
    use ramure_domain::hosts::model::host::TunnelKind;
    use ramure_domain::hosts::use_cases::Book;
    use std::sync::Arc;

    fn host(alias: &str, group: &str) -> Host {
        Host { alias: alias.into(), hostname: format!("{alias}.example.net"), port: 22, group: group.into(), ..Host::default() }
    }

    /// The host book as the application uses it, on this database.
    fn book(store: Store) -> (Arc<Store>, Book) {
        let store = Arc::new(store);
        (store.clone(), Book { hosts: store, clock: Arc::new(System), ids: Arc::new(System) })
    }

    #[test]
    fn hosts_are_saved_updated_and_soft_deleted() {
        let (store, book) = book(Store::in_memory().unwrap());
        assert!(store.list().unwrap().is_empty());

        let mut vps = book.save(Host { tags: vec![" prod ".into(), "".into(), "web".into()], ..host("vps", "Servers") }).unwrap();
        assert_eq!(vps.id.len(), 36);
        assert_eq!(vps.tags, vec!["prod", "web"]);
        book.save(host("workshop", "")).unwrap();

        // Without a group first, then by alias.
        let aliases: Vec<_> = store.list().unwrap().into_iter().map(|h| h.alias).collect();
        assert_eq!(aliases, vec!["workshop", "vps"]);

        vps.port = 2222;
        vps.auth = "anything".into();
        vps.startup_command = "cd /srv/docker".into();
        vps.default_folder = "  /var/www ".into();
        let saved = book.save(vps.clone()).unwrap();
        assert_eq!(saved.id, vps.id);
        let listed = store.list().unwrap();
        assert_eq!(listed.len(), 2);
        assert_eq!((listed[1].port, listed[1].auth.as_str()), (2222, "auto"));
        assert_eq!(listed[1].startup_command, "cd /srv/docker");
        assert_eq!(listed[1].default_folder, "/var/www");
        assert_eq!(listed[1].tags, vec!["prod", "web"]);

        store.delete(&vps.id, 1).unwrap();
        assert_eq!(store.list().unwrap().len(), 1);
        // The row still exists, marked as deleted.
        let rows: i64 = store.conn().unwrap().query_row("SELECT count(*) FROM hosts", [], |r| r.get(0)).unwrap();
        assert_eq!(rows, 2);
    }

    /// The table of version 1, before the tunnels.
    const SCHEMA_V1: &str = "
    CREATE TABLE hosts (
        id              TEXT PRIMARY KEY,
        alias           TEXT NOT NULL,
        hostname        TEXT NOT NULL,
        port            INTEGER NOT NULL DEFAULT 22,
        user            TEXT NOT NULL DEFAULT '',
        auth            TEXT NOT NULL DEFAULT 'auto',
        key_path        TEXT NOT NULL DEFAULT '',
        grp             TEXT NOT NULL DEFAULT '',
        tags            TEXT NOT NULL DEFAULT '',
        color           TEXT NOT NULL DEFAULT '',
        startup_command TEXT NOT NULL DEFAULT '',
        sftp_remote_dir TEXT NOT NULL DEFAULT '',
        sftp_local_dir  TEXT NOT NULL DEFAULT '',
        log_sessions    INTEGER NOT NULL DEFAULT 0,
        proxy_jump      INTEGER NOT NULL DEFAULT 0,
        updated_at      INTEGER NOT NULL,
        deleted         INTEGER NOT NULL DEFAULT 0
    );
    PRAGMA user_version = 1;
    ";

    fn version(store: &Store) -> i32 {
        store.conn().unwrap().pragma_query_value(None, "user_version", |row| row.get(0)).unwrap()
    }

    fn tunnels() -> Vec<Tunnel> {
        vec![
            Tunnel {
                id: "t1".into(),
                name: " database ".into(),
                kind: TunnelKind::Local,
                listen_port: 5433,
                target_host: " localhost ".into(),
                target_port: 5432,
                bind_any: false,
                autostart: true,
            },
            Tunnel {
                id: "t2".into(),
                kind: TunnelKind::Remote,
                listen_port: 8080,
                target_host: "localhost".into(),
                target_port: 3000,
                bind_any: true,
                autostart: false,
                ..Tunnel::default()
            },
            Tunnel { id: "t3".into(), kind: TunnelKind::Socks, listen_port: 1080, ..Tunnel::default() },
        ]
    }

    #[test]
    fn a_version_1_book_gains_the_tunnels_and_keeps_its_rows() {
        let dir = std::env::temp_dir().join(format!("ramure-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("ramure.db");
        {
            let conn = Connection::open(&file).unwrap();
            conn.execute_batch(SCHEMA_V1).unwrap();
            conn.execute(
                "INSERT INTO hosts (id, alias, hostname, port, user, tags, updated_at)
                 VALUES ('h1', 'vps', 'vps.example.net', 2222, 'deploy', 'prod,web', 1)",
                [],
            )
            .unwrap();
        }

        let (store, book) = book(Store::open(&file).unwrap());
        assert_eq!(version(&store), SCHEMA_VERSION);
        let hosts = store.list().unwrap();
        assert_eq!(hosts.len(), 1);
        let vps = &hosts[0];
        assert_eq!((vps.id.as_str(), vps.alias.as_str(), vps.port, vps.user.as_str()), ("h1", "vps", 2222, "deploy"));
        assert_eq!(vps.tags, vec!["prod", "web"]);
        assert_eq!(vps.tunnels, vec![]);

        // The migrated book takes tunnels, and opening it again changes nothing.
        book.save(Host { tunnels: tunnels(), ..vps.clone() }).unwrap();
        drop((store, book));
        let store = Store::open(&file).unwrap();
        assert_eq!(version(&store), SCHEMA_VERSION);
        assert_eq!(store.list().unwrap()[0].tunnels.len(), 3);
        assert_eq!(store.list().unwrap()[0].protocol, "ssh");
        drop(store);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_trusted_certificate_is_kept_by_address_and_forgotten() {
        let store = Store::in_memory().unwrap();
        assert_eq!(store.trusted("ftp.example.com", 21), None);
        store.trust("FTP.example.com ", 21, "AB:CD").unwrap();
        assert_eq!(store.trusted("ftp.example.com", 21).as_deref(), Some("AB:CD"));
        assert_eq!(store.trusted("ftp.example.com", 990), None);
        store.trust("ftp.example.com", 21, "EF:01").unwrap();
        assert_eq!(store.trusted("ftp.example.com", 21).as_deref(), Some("EF:01"));
        store.forget("ftp.example.com", 21).unwrap();
        assert_eq!(store.trusted("ftp.example.com", 21), None);
    }

    #[test]
    fn an_instance_is_still_there_after_a_restart() {
        let dir = std::env::temp_dir().join(format!("ramure-forges-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let open = || Store::open(&dir.join("ramure.db")).unwrap();
        let instance = |address: &str, version: &str| Instance { address: address.into(), username: "ada".into(), name: "Ada Lovelace".into(), version: version.into() };
        let store = open();
        assert_eq!(store.instances(), Ok(vec![]));
        ForgeBook::write(&store, &instance("https://git.example.com", "18.5.0")).unwrap();
        ForgeBook::write(&store, &instance("https://example.com/gitlab", "17.11.2")).unwrap();
        // Connected again, it takes the place of the one before.
        ForgeBook::write(&store, &instance("https://git.example.com", "18.6.0")).unwrap();
        drop(store);
        let store = open();
        assert_eq!(store.instances(), Ok(vec![instance("https://example.com/gitlab", "17.11.2"), instance("https://git.example.com", "18.6.0")]));
        store.remove("https://git.example.com").unwrap();
        store.remove("https://git.example.com").unwrap();
        assert_eq!(store.instances().unwrap().len(), 1);
        drop(store);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_new_book_is_at_the_current_version() {
        let (store, book) = book(Store::in_memory().unwrap());
        assert_eq!(version(&store), SCHEMA_VERSION);
        assert!(book.save(host("vps", "")).unwrap().tunnels.is_empty());
    }

    #[test]
    fn tunnels_round_trip_with_their_host() {
        let (store, book) = book(Store::in_memory().unwrap());
        let saved = book.save(Host { tunnels: tunnels(), ..host("vps", "") }).unwrap();
        assert_eq!((saved.tunnels[0].name.as_str(), saved.tunnels[0].target_host.as_str()), ("database", "localhost"));
        assert_eq!(store.list().unwrap(), vec![saved.clone()]);

        // An update replaces them.
        let fewer = book.save(Host { tunnels: saved.tunnels[1..2].to_vec(), ..saved.clone() }).unwrap();
        assert_eq!(store.list().unwrap()[0].tunnels, fewer.tunnels);

        // A value that cannot be read gives no tunnels rather than a book that cannot be opened.
        store.conn().unwrap().execute("UPDATE hosts SET tunnels = 'not json'", []).unwrap();
        assert!(store.list().unwrap()[0].tunnels.is_empty());
    }

    #[test]
    fn the_file_survives_a_reopen() {
        let dir = std::env::temp_dir().join(format!("ramure-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("ramure.db");
        book(Store::open(&file).unwrap()).1.save(host("vps", "")).unwrap();
        assert_eq!(Store::open(&file).unwrap().list().unwrap()[0].alias, "vps");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
