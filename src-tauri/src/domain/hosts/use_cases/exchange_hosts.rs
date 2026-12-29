use std::sync::{Arc, Mutex};

use async_trait::async_trait;

use super::Book;
use crate::hosts::model::host::Host;
use crate::hosts::model::hostfile::{self, Found, KeyPlan, Preview, Row};
use crate::hosts::model::reports::{Exported, ImportReport, Imported};
use crate::hosts::model::secret::account_of;
use crate::hosts::model::{filezilla, key, putty, ssh_config, ssh_config_export};
use crate::hosts::ports::primary::ExchangeHosts;
use crate::hosts::ports::secondary::{HostFiles, KeyFiles, SecretStore, SshConfig, Unread};
use crate::shared::model::user::User;

pub struct Exchange {
    book: Book,
    ssh_config: Arc<dyn SshConfig>,
    keys: Arc<dyn KeyFiles>,
    files: Arc<dyn HostFiles>,
    secrets: Arc<dyn SecretStore>,
    user: User,
    /// The import read, waiting for the user to choose: the passwords it holds stay here, never in
    /// the interface.
    pending: Mutex<Option<(Vec<Found>, Vec<Row>)>>,
}

impl Exchange {
    pub fn new(
        book: Book,
        ssh_config: Arc<dyn SshConfig>,
        keys: Arc<dyn KeyFiles>,
        files: Arc<dyn HostFiles>,
        secrets: Arc<dyn SecretStore>,
        user: User,
    ) -> Self {
        Exchange { book, ssh_config, keys, files, secrets, user, pending: Mutex::default() }
    }

    /// The text of `~/.ssh/config` for an export: empty without a file.
    fn config_text(&self) -> Result<String, String> {
        self.ssh_config.read().map(Option::unwrap_or_default).map_err(|e| match e {
            Unread::NoHome(advice) => advice,
            Unread::NotText { .. } => "~/.ssh/config is not in UTF-8: save it as UTF-8 in an editor, then try again.".into(),
            Unread::Refused { said, .. } => {
                format!("~/.ssh/config could not be read: check that your account can read it, then open the dialog again. ({said})")
            }
        })
    }

    /// The SSH hosts of the book: an FTP host has nothing to do in `~/.ssh/config`.
    fn ssh_hosts(&self) -> Result<Vec<Host>, String> {
        Ok(self.book.hosts.list()?.into_iter().filter(|h| h.protocol != "ftp").collect())
    }

    /// Adds the hosts of the rows `chosen`, under the names of their rows; with `remember`, the
    /// passwords they carry go into the system keyring.
    async fn apply(&self, found: &[Found], rows: &[Row], chosen: &[usize], remember: bool) -> Result<Imported, String> {
        let mut done = Imported { added: 0, passwords_refused: 0, keys_converted: 0, keys_failed: Vec::new() };
        for row in rows.iter().filter(|r| r.status != "refused" && chosen.contains(&r.index)) {
            let Some(item) = found.get(row.index) else { continue };
            let mut host = Host { id: String::new(), alias: row.alias.clone(), ..item.host.clone() };
            // A key OpenSSH cannot read as it is: converted, or the host comes without it.
            let converted = match &item.key {
                Some(KeyPlan::Convert { source, .. }) if self.user.home.is_some() => {
                    match key::name_of(source).and_then(|name| self.keys.import(source, name)) {
                        Ok(key) => {
                            done.keys_converted += 1;
                            Some(key.path)
                        }
                        Err(e) => {
                            done.keys_failed.push(format!("{}: {e}", host.alias));
                            None
                        }
                    }
                }
                _ => None,
            };
            if item.key.is_some() {
                match converted {
                    Some(path) => (host.auth, host.key_path) = ("keyFile".into(), path),
                    None => (host.auth, host.key_path) = ("auto".into(), String::new()),
                }
            }
            let saved = self.book.save(host)?;
            done.added += 1;
            if let (true, Some(password)) = (remember, &item.password)
                && self.secrets.keep(&account_of(&saved, &self.user), password).await.is_err()
            {
                done.passwords_refused += 1;
            }
        }
        Ok(done)
    }
}

#[async_trait]
impl ExchangeHosts for Exchange {
    fn import_ssh_config(&self) -> Result<ImportReport, String> {
        let text = self.ssh_config.read().map_err(|e| match e {
            Unread::NoHome(advice) => advice,
            Unread::NotText { path } => format!("{path}: stream did not contain valid UTF-8"),
            Unread::Refused { path, said } => format!("{path}: {said}"),
        })?;
        let text = text.ok_or("~/.ssh/config was not found: there is no host to import.")?;
        let known: Vec<String> = self.book.hosts.list()?.into_iter().map(|h| h.alias.to_lowercase()).collect();
        let mut done = ImportReport { added: 0, skipped: 0 };
        for entry in ssh_config::parse(&text) {
            if known.contains(&entry.alias.to_lowercase()) {
                done.skipped += 1;
                continue;
            }
            self.book.save(Host {
                alias: entry.alias,
                hostname: entry.hostname,
                port: entry.port,
                user: entry.user.unwrap_or_default(),
                auth: if entry.identity_file.is_some() { "keyFile".into() } else { "auto".into() },
                key_path: entry.identity_file.unwrap_or_default(),
                group: "Imported from ~/.ssh/config".into(),
                proxy_jump: entry.proxy_jump,
                ..Host::default()
            })?;
            done.added += 1;
        }
        Ok(done)
    }

    fn preview_ssh_config(&self, ids: Option<&[String]>) -> Result<Vec<ssh_config_export::Row>, String> {
        let text = self.config_text()?;
        let mut hosts = self.ssh_hosts()?;
        if let Some(ids) = ids {
            hosts.retain(|h| ids.contains(&h.id));
        }
        Ok(ssh_config_export::plan(&text, &hosts))
    }

    fn export_ssh_config(&self, ids: &[String]) -> Result<Exported, String> {
        // The whole book, so that two hosts with the same name see each other.
        let hosts = self.ssh_hosts()?;
        let (written, count) = ssh_config_export::apply(&self.config_text()?, &hosts, ids);
        if count == 0 {
            return Err("None of the checked hosts needs to be written: the file has changed in the meantime. Close the dialog and open it again.".into());
        }
        let backup = self.ssh_config.replace(&written)?;
        Ok(Exported { count, backup, written })
    }

    fn undo_ssh_config(&self, written: &str, had_backup: bool) -> Result<(), String> {
        if self.config_text()? != written {
            return Err("~/.ssh/config has changed since the export: it was left as it is. The old file is in ~/.ssh/config.ramure.bak.".into());
        }
        self.ssh_config.restore(had_backup)
    }

    fn export_file(&self, ids: &[String], path: &str) -> Result<usize, String> {
        let hosts: Vec<Host> = self.book.hosts.list()?.into_iter().filter(|h| ids.contains(&h.id)).collect();
        self.files.write_text(path, &hostfile::write(&hosts, self.user.ssh_folder().ok().as_deref()))?;
        Ok(hosts.len())
    }

    fn preview_import(&self, source: &str, path: &str) -> Result<Preview, String> {
        let mut found = match source {
            "ramure" => hostfile::read(&self.files.read_text(path)?)?,
            "filezilla" => filezilla::read(&self.files.read_text(path)?)?,
            // A folder of session files on Linux, a .reg export on Windows.
            "putty" if self.files.is_folder(path) => putty::read_files(self.files.texts_of(path)?)?,
            "putty" => putty::read_reg(&self.files.read_bytes(path)?)?,
            _ => return Err(format!("Unknown source: {source}.")),
        };
        self.files.find_keys(&mut found);
        // A key that a file of Ramure names was one that OpenSSH reads.
        if source != "ramure" {
            self.files.plan_keys(&mut found);
        }
        let preview = hostfile::plan(&found, &self.book.hosts.list()?);
        if let Ok(mut held) = self.pending.lock() {
            *held = Some((found, preview.rows.clone()));
        }
        Ok(preview)
    }

    async fn import(&self, chosen: &[usize], remember: bool) -> Result<Imported, String> {
        let held = self.pending.lock().map_err(|_| "The import was lost: choose the file again.".to_string())?.take();
        let (found, rows) = held.ok_or("The import was lost: choose the file again.")?;
        self.apply(&found, &rows, chosen, remember).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hosts::ports::secondary::HostBook;
    use crate::memory::hosts::{MemoryBook, MemoryConfig, MemoryFiles, MemoryKeys, MemorySecrets};
    use crate::memory::shared::Counter;

    /// The use case, and the adapters in memory that it works with.
    struct Bench {
        book: Arc<MemoryBook>,
        config: Arc<MemoryConfig>,
        keys: Arc<MemoryKeys>,
        files: Arc<MemoryFiles>,
        secrets: Arc<MemorySecrets>,
        exchange: Exchange,
    }

    fn bench(book: MemoryBook, config: MemoryConfig, keys: MemoryKeys, files: MemoryFiles, secrets: MemorySecrets) -> Bench {
        let (book, config, keys, files, secrets) = (Arc::new(book), Arc::new(config), Arc::new(keys), Arc::new(files), Arc::new(secrets));
        let user = User { name: "ada".into(), home: Some("/home/ada".into()) };
        let entering = Book { hosts: book.clone(), clock: Arc::new(Counter::default()), ids: Arc::new(Counter::default()) };
        let exchange = Exchange::new(entering, config.clone(), keys.clone(), files.clone(), secrets.clone(), user);
        Bench { book, config, keys, files, secrets, exchange }
    }

    fn with_files(book: Vec<Host>, files: &[(&str, &str)]) -> Bench {
        bench(MemoryBook::of(book), MemoryConfig::of(Ok(None)), MemoryKeys::default(), MemoryFiles::of(files), MemorySecrets::default())
    }

    fn with_config(book: Vec<Host>, config: Result<Option<&str>, Unread>) -> Bench {
        bench(MemoryBook::of(book), MemoryConfig::of(config), MemoryKeys::default(), MemoryFiles::default(), MemorySecrets::default())
    }

    fn host(alias: &str, user: &str, hostname: &str) -> Host {
        let id = format!("saved-{alias}");
        Host { id, alias: alias.into(), user: user.into(), hostname: hostname.into(), port: 22, protocol: "ssh".into(), auth: "auto".into(), ..Host::default() }
    }

    fn aliases(bench: &Bench) -> Vec<String> {
        let mut aliases: Vec<_> = bench.book.list().unwrap().into_iter().map(|h| h.alias).collect();
        aliases.sort();
        aliases
    }

    /// A file of FileZilla with one SFTP server: its `Logontype` and what goes with it.
    fn filezilla(logon: &str) -> String {
        format!(
            "<FileZilla3><Servers><Server><Host>files.example</Host><Port>22</Port><Protocol>1</Protocol>\
             <User>alice</User>{logon}<Name>files</Name></Server></Servers></FileZilla3>"
        )
    }

    #[tokio::test]
    async fn an_import_adds_the_rows_chosen_under_their_names() {
        let text = hostfile::write(&[host("web", "root", "10.0.0.1"), host("db", "postgres", "10.0.0.7"), host("cache", "", "10.0.0.3")], None);
        let bench = with_files(vec![host("web", "deploy", "10.0.0.9")], &[("hosts.json", &text)]);
        assert_eq!(bench.exchange.preview_import("ramure", "hosts.json").unwrap().rows.len(), 3);
        assert_eq!(bench.exchange.import(&[0, 1], false).await.unwrap().added, 2);
        assert_eq!(aliases(&bench), ["db", "web", "web (2)"]);
        // Each has its own identifier, and the host already there has not moved.
        let hosts = bench.book.list().unwrap();
        assert_eq!(hosts.iter().map(|h| h.id.as_str()).collect::<std::collections::HashSet<_>>().len(), 3);
        assert_eq!(hosts.iter().find(|h| h.alias == "web").unwrap().hostname, "10.0.0.9");
        // What was read is used once.
        assert_eq!(bench.exchange.import(&[2], false).await.unwrap_err(), "The import was lost: choose the file again.");
        assert_eq!(aliases(&bench).len(), 3);
    }

    #[tokio::test]
    async fn a_host_whose_key_cannot_come_is_added_without_it() {
        let bench = with_files(vec![], &[("sites.xml", &filezilla("<Logontype>5</Logontype><Keyfile>/nowhere/id.ppk</Keyfile>"))]);
        let preview = bench.exchange.preview_import("filezilla", "sites.xml").unwrap();
        assert_eq!(preview.rows[0].detail, "alice@files.example · without its key: /nowhere/id.ppk is not on this machine; SSH agent and default keys");
        assert_eq!(preview.keys, 0);
        let done = bench.exchange.import(&[0], false).await.unwrap();
        assert_eq!((done.added, done.keys_converted), (1, 0));
        let saved = bench.book.list().unwrap().remove(0);
        assert_eq!((saved.auth.as_str(), saved.key_path.as_str()), ("auto", ""));
    }

    #[tokio::test]
    async fn a_putty_key_is_converted_into_the_ssh_folder_or_its_host_says_why_it_was_not() {
        let sites = filezilla("<Logontype>5</Logontype><Keyfile>/keys/id_web.ppk</Keyfile>");
        let files = [("sites.xml", sites.as_str()), ("/keys/id_web.ppk", "PuTTY-User-Key-File-3: ssh-ed25519\nEncryption: none\n")];
        let bench = with_files(vec![], &files);
        assert_eq!(bench.exchange.preview_import("filezilla", "sites.xml").unwrap().keys, 1);
        assert_eq!(bench.exchange.import(&[0], false).await.unwrap().keys_converted, 1);
        assert!(bench.keys.holds("id_web"));
        let saved = bench.book.list().unwrap().remove(0);
        assert_eq!((saved.auth.as_str(), saved.key_path.as_str()), ("keyFile", "~/.ssh/id_web"));

        // The name was taken since the preview: the host comes without its key.
        let bench = with_files(vec![], &files);
        bench.exchange.preview_import("filezilla", "sites.xml").unwrap();
        bench.keys.generate("id_web", "", "").unwrap();
        let done = bench.exchange.import(&[0], false).await.unwrap();
        assert_eq!((done.added, done.keys_converted, done.keys_failed), (1, 0, vec!["files: “id_web” already exists.".to_string()]));
        assert_eq!(bench.book.list().unwrap()[0].auth, "auto");
    }

    #[tokio::test]
    async fn a_password_goes_into_the_keyring_only_when_asked() {
        // `s3cret`, as FileZilla writes it.
        let sites = filezilla(r#"<Logontype>1</Logontype><Pass encoding="base64">czNjcmV0</Pass>"#);
        let account = "ssh-password:alice@files.example:22";
        let bench = with_files(vec![], &[("sites.xml", &sites)]);
        let preview = bench.exchange.preview_import("filezilla", "sites.xml").unwrap();
        assert_eq!((preview.passwords, preview.rows[0].detail.as_str()), (1, "alice@files.example · password found in the file"));
        bench.exchange.import(&[0], false).await.unwrap();
        assert_eq!(bench.secrets.kept(account), None);
        // Already in the book: no row, and no password to remember.
        let again = bench.exchange.preview_import("filezilla", "sites.xml").unwrap();
        assert_eq!((again.rows.len(), again.up_to_date, again.passwords), (0, 1, 0));

        let bench = with_files(vec![], &[("sites.xml", &sites)]);
        bench.exchange.preview_import("filezilla", "sites.xml").unwrap();
        assert_eq!(bench.exchange.import(&[0], true).await.unwrap().passwords_refused, 0);
        assert_eq!(bench.secrets.kept(account).as_deref(), Some("s3cret"));

        // A keyring that refuses does not stop the import: it is counted.
        let files = MemoryFiles::of(&[("sites.xml", &sites)]);
        let bench = self::bench(MemoryBook::default(), MemoryConfig::of(Ok(None)), MemoryKeys::default(), files, MemorySecrets::locked());
        bench.exchange.preview_import("filezilla", "sites.xml").unwrap();
        let done = bench.exchange.import(&[0], true).await.unwrap();
        assert_eq!((done.added, done.passwords_refused), (1, 1));
    }

    #[test]
    fn the_sources_are_read_from_a_file_or_from_a_folder() {
        let session = "HostName=10.0.0.7\nPortNumber=2222\nUserName=postgres\nProtocol=ssh\n";
        let bench = with_files(vec![], &[("sessions/db", session), ("notes.txt", "nothing")]);
        assert_eq!(bench.exchange.preview_import("putty", "sessions").unwrap().rows[0].alias, "db");
        assert_eq!(bench.exchange.preview_import("ramure", "gone.json").unwrap_err(), "This file was not found: choose it again.");
        assert_eq!(bench.exchange.preview_import("ramure", "notes.txt").unwrap_err(), "This is not a file of hosts exported by Ramure.");
        assert_eq!(bench.exchange.preview_import("winscp", "notes.txt").unwrap_err(), "Unknown source: winscp.");
    }

    #[test]
    fn the_hosts_chosen_are_written_in_a_file_with_portable_keys() {
        let mut web = host("web", "deploy", "10.0.0.9");
        (web.auth, web.key_path) = ("keyFile".into(), "/home/ada/.ssh/id_web".into());
        let bench = with_files(vec![web, host("db", "", "10.0.0.7")], &[]);
        assert_eq!(bench.exchange.export_file(&["saved-web".into(), "gone".into()], "out.json"), Ok(1));
        let found = hostfile::read(&bench.files.text("out.json").unwrap()).unwrap();
        assert_eq!((found.len(), found[0].host.alias.as_str(), found[0].host.key_path.as_str()), (1, "web", "~/.ssh/id_web"));
    }

    #[test]
    fn import_skips_known_aliases() {
        let config = "Host vps\n  HostName old.example.net\nHost internal\n  HostName 10.0.2.15\n  User deploy\n  IdentityFile ~/.ssh/id_ed25519\n  ProxyJump bastion\n";
        let bench = with_config(vec![host("VPS", "", "vps.example.net")], Ok(Some(config)));
        assert_eq!(bench.exchange.import_ssh_config(), Ok(ImportReport { added: 1, skipped: 1 }));
        let hosts = bench.book.list().unwrap();
        let imported = hosts.iter().find(|h| h.alias == "internal").unwrap();
        assert_eq!((imported.user.as_str(), imported.group.as_str()), ("deploy", "Imported from ~/.ssh/config"));
        assert_eq!((imported.auth.as_str(), imported.key_path.as_str()), ("keyFile", "~/.ssh/id_ed25519"));
        assert!(imported.proxy_jump);
        // The host already there is not overwritten.
        assert_eq!(hosts.iter().find(|h| h.alias == "VPS").unwrap().hostname, "vps.example.net");
        assert_eq!(bench.exchange.import_ssh_config(), Ok(ImportReport { added: 0, skipped: 2 }));
    }

    #[test]
    fn a_config_that_cannot_be_read_says_what_to_do() {
        let refused = Unread::Refused { path: "/home/ada/.ssh/config".into(), said: "Permission denied".into() };
        let said = |unread: Result<Option<&str>, Unread>| {
            let bench = with_config(vec![], unread);
            (bench.exchange.import_ssh_config().unwrap_err(), bench.exchange.preview_ssh_config(None).err())
        };
        assert_eq!(said(Ok(None)), ("~/.ssh/config was not found: there is no host to import.".into(), None));
        assert_eq!(
            said(Err(refused)),
            (
                "/home/ada/.ssh/config: Permission denied".into(),
                Some("~/.ssh/config could not be read: check that your account can read it, then open the dialog again. (Permission denied)".into())
            )
        );
        assert_eq!(
            said(Err(Unread::NotText { path: "/home/ada/.ssh/config".into() })),
            (
                "/home/ada/.ssh/config: stream did not contain valid UTF-8".into(),
                Some("~/.ssh/config is not in UTF-8: save it as UTF-8 in an editor, then try again.".into())
            )
        );
        assert_eq!(said(Err(Unread::NoHome("Set HOME.".into()))), ("Set HOME.".into(), Some("Set HOME.".into())));
    }

    #[test]
    fn an_export_is_undone_unless_the_file_has_changed_since() {
        const FILE: &str = "# My servers\nHost vps\n    HostName vps.example.net\n";
        let mut site = host("site", "u123", "ftp.example.com");
        site.protocol = "ftp".into();
        let bench = with_config(vec![host("new", "", "10.0.0.9"), site], Ok(Some(FILE)));
        // An FTP host has nothing to do there, even when it is asked for.
        let ids = ["saved-new".to_string(), "saved-site".to_string()];
        assert_eq!(bench.exchange.preview_ssh_config(Some(&ids)).unwrap().iter().map(|r| r.alias.as_str()).collect::<Vec<_>>(), ["new"]);
        let done = bench.exchange.export_ssh_config(&ids).unwrap();
        assert_eq!((done.count, done.backup.is_some()), (1, true));
        assert_eq!(bench.config.read(), Ok(Some(done.written.clone())));
        assert!(bench.exchange.undo_ssh_config("another text", true).unwrap_err().contains("has changed since the export"));
        assert_eq!(bench.config.read(), Ok(Some(done.written.clone())));
        bench.exchange.undo_ssh_config(&done.written, true).unwrap();
        assert_eq!(bench.config.read(), Ok(Some(FILE.into())));
        // Nothing to write: refused, nothing moves.
        assert!(bench.exchange.export_ssh_config(&[]).unwrap_err().starts_with("None of the checked hosts"));
        assert_eq!(bench.config.read(), Ok(Some(FILE.into())));
    }
}
