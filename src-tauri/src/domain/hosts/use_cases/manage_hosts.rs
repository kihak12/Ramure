use std::sync::Arc;

use super::Book;
use crate::hosts::model::host::Host;
use crate::hosts::model::key::DEFAULT_KEYS;
use crate::hosts::model::reports::Defaults;
use crate::hosts::model::secret::{account_of, orphaned};
use crate::hosts::model::ssh_config;
use crate::hosts::ports::primary::ManageHosts;
use crate::hosts::ports::secondary::{KeyFiles, SecretStore, SshConfig, TrustedCertificates};
use crate::shared::model::user::User;

pub struct Hosts {
    pub book: Book,
    pub certificates: Arc<dyn TrustedCertificates>,
    pub secrets: Arc<dyn SecretStore>,
    pub keys: Arc<dyn KeyFiles>,
    pub ssh_config: Arc<dyn SshConfig>,
    pub user: User,
}

impl Hosts {
    /// Forgets the password kept for `account` if no host uses it any more.
    fn forget_if_orphaned(&self, account: &str) {
        if self.book.hosts.list().is_ok_and(|hosts| orphaned(&hosts, account, &self.user)) {
            self.secrets.forget_later(account);
        }
    }
}

impl ManageHosts for Hosts {
    fn list(&self) -> Result<Vec<Host>, String> {
        self.book.hosts.list()
    }

    fn save(&self, host: Host) -> Result<Host, String> {
        let previous = if host.id.is_empty() { None } else { self.list()?.into_iter().find(|h| h.id == host.id) };
        let saved = self.book.save(host)?;
        let account = account_of(&saved, &self.user);
        if let Some(old) = previous.map(|h| account_of(&h, &self.user)).filter(|old| *old != account) {
            self.forget_if_orphaned(&old);
        }
        Ok(saved)
    }

    fn delete(&self, id: &str) -> Result<(), String> {
        let gone = self.list()?.into_iter().find(|h| h.id == id);
        self.book.hosts.delete(id, self.book.clock.now())?;
        if let Some(host) = gone {
            self.forget_if_orphaned(&account_of(&host, &self.user));
        }
        Ok(())
    }

    fn defaults(&self) -> Defaults {
        let text = self.ssh_config.read().ok().flatten();
        Defaults {
            user: self.user.name.clone(),
            hosts: text.map(|text| ssh_config::parse(&text)).unwrap_or_default(),
            key_files: DEFAULT_KEYS.iter().filter(|name| self.keys.holds(name)).map(|name| format!("~/.ssh/{name}")).collect(),
        }
    }

    fn certificate_trusted(&self, host: &str, port: u16) -> bool {
        self.certificates.trusted(host, port).is_some()
    }

    fn forget_certificate(&self, host: &str, port: u16) -> Result<(), String> {
        self.certificates.forget(host, port)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::hosts::{MemoryBook, MemoryCertificates, MemoryConfig, MemoryKeys, MemorySecrets};
    use crate::memory::shared::Counter;

    struct Bench {
        certificates: Arc<MemoryCertificates>,
        secrets: Arc<MemorySecrets>,
        hosts: Hosts,
    }

    fn bench() -> Bench {
        let (certificates, secrets) = (Arc::new(MemoryCertificates::default()), Arc::new(MemorySecrets::default()));
        let hosts = Hosts {
            book: Book { hosts: Arc::new(MemoryBook::default()), clock: Arc::new(Counter::default()), ids: Arc::new(Counter::default()) },
            certificates: certificates.clone(),
            secrets: secrets.clone(),
            keys: Arc::new(MemoryKeys::named(&["id_rsa", "id_web", "id_ed25519"])),
            ssh_config: Arc::new(MemoryConfig::of(Ok(Some("Host web\n  HostName 10.0.0.9\n")))),
            user: User { name: "ada".into(), home: Some("/home/ada".into()) },
        };
        Bench { certificates, secrets, hosts }
    }

    fn host(alias: &str, user: &str, hostname: &str) -> Host {
        Host { alias: alias.into(), user: user.into(), hostname: hostname.into(), ..Host::default() }
    }

    #[test]
    fn a_new_host_receives_an_identifier_and_an_update_keeps_it() {
        let Bench { hosts, .. } = bench();
        let saved = hosts.save(host(" web ", "", "10.0.0.9")).unwrap();
        assert_eq!((saved.id.as_str(), saved.alias.as_str(), saved.port, saved.updated_at), ("id-1", "web", 22, 1));
        let moved = hosts.save(Host { port: 2222, updated_at: 0, ..saved }).unwrap();
        assert_eq!((moved.id.as_str(), moved.port, moved.updated_at), ("id-1", 2222, 2));
        assert_eq!(hosts.list(), Ok(vec![moved]));
        // What cannot be saved leaves the book as it is.
        assert_eq!(hosts.save(host("", "", "10.0.0.9")).unwrap_err(), "Enter a name for the host.");
        assert_eq!(hosts.save(host("db", "", " ")).unwrap_err(), "Enter an address for the host.");
        assert_eq!(hosts.list().unwrap().len(), 1);
    }

    #[test]
    fn the_password_of_an_address_goes_with_the_last_host_that_uses_it() {
        let Bench { hosts, secrets, .. } = bench();
        let web = hosts.save(host("web", "deploy", "10.0.0.9")).unwrap();
        let twin = hosts.save(host("twin", "deploy", "10.0.0.9")).unwrap();
        let account = "ssh-password:deploy@10.0.0.9:22";
        secrets.put(account, "s3cret");
        // Another name, the same account.
        let web = hosts.save(Host { alias: "front".into(), ..web }).unwrap();
        // Another address: the other host still uses the old one.
        hosts.save(Host { hostname: "10.0.0.1".into(), ..web }).unwrap();
        assert_eq!(secrets.kept(account).as_deref(), Some("s3cret"));
        hosts.save(Host { user: "root".into(), ..twin }).unwrap();
        assert_eq!(secrets.kept(account), None);
    }

    #[test]
    fn deleting_a_host_forgets_its_password_unless_another_uses_it() {
        let Bench { hosts, secrets, .. } = bench();
        // Without a user, the account is that of the user of this machine.
        let web = hosts.save(host("web", "", "10.0.0.9")).unwrap();
        let twin = hosts.save(host("twin", "ada", "10.0.0.9")).unwrap();
        let account = "ssh-password:ada@10.0.0.9:22";
        secrets.put(account, "s3cret");
        hosts.delete(&web.id).unwrap();
        assert_eq!(secrets.kept(account).as_deref(), Some("s3cret"));
        hosts.delete(&twin.id).unwrap();
        assert_eq!(secrets.kept(account), None);
        assert_eq!(hosts.list(), Ok(vec![]));
        // A host that is not there: nothing to forget, and no error.
        assert_eq!(hosts.delete("gone"), Ok(()));
    }

    #[test]
    fn the_form_offers_the_user_the_hosts_of_the_config_and_the_default_keys() {
        let Bench { hosts, .. } = bench();
        let defaults = hosts.defaults();
        assert_eq!(defaults.user, "ada");
        assert_eq!(defaults.hosts.iter().map(|h| h.alias.as_str()).collect::<Vec<_>>(), ["web"]);
        // In the order of OpenSSH, and none of the others.
        assert_eq!(defaults.key_files, ["~/.ssh/id_ed25519", "~/.ssh/id_rsa"]);
    }

    #[test]
    fn a_trusted_certificate_is_known_until_it_is_forgotten() {
        let Bench { hosts, certificates, .. } = bench();
        assert!(!hosts.certificate_trusted("ftp.example.com", 21));
        certificates.trust("ftp.example.com", 21, "AB:CD").unwrap();
        assert!(hosts.certificate_trusted("ftp.example.com", 21));
        hosts.forget_certificate("ftp.example.com", 21).unwrap();
        assert!(!hosts.certificate_trusted("ftp.example.com", 21));
    }
}
