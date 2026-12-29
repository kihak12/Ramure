//! The releases of Ramure on GitHub, through the updater of Tauri: asking for the last one,
//! downloading its installer, checking its signature and running it.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use ramure_domain::desktop::model::update::{Available, CheckFailed, DownloadFailed, InstallFailed, ThisCopy};
use ramure_domain::desktop::ports::secondary::{Release, Releases};
use tauri::AppHandle;
use tauri::utils::config::BundleType;
use tauri_plugin_updater::{Error, Update, UpdaterExt};

pub struct GitHubReleases(pub AppHandle);

/// A release, as the updater of Tauri read it.
struct Published(Update);

/// The copy of Ramure that runs.
pub fn this_copy(app: &AppHandle) -> ThisCopy {
    ThisCopy {
        version: app.package_info().version.to_string(),
        development: tauri::is_dev(),
        installer: installer(tauri::utils::platform::bundle_type().as_ref()),
        public_key: pubkey(app),
    }
}

/// The installer of this copy, by the name the release gives it.
fn installer(bundle: Option<&BundleType>) -> Option<&'static str> {
    match bundle? {
        BundleType::Deb => Some("deb"),
        BundleType::AppImage => Some("appimage"),
        BundleType::Nsis => Some("nsis"),
        _ => None,
    }
}

/// The public key of the releases, from `tauri.conf.json`.
fn pubkey(app: &AppHandle) -> String {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|updater| updater.get("pubkey"))
        .and_then(|key| key.as_str())
        .unwrap_or_default()
        .to_string()
}

#[async_trait]
impl Releases for GitHubReleases {
    async fn newer(&self) -> Result<Option<Arc<dyn Release>>, CheckFailed> {
        let updater = self.0.updater_builder().timeout(Duration::from_secs(20)).build().map_err(check_failure)?;
        let found = updater.check().await.map_err(check_failure)?;
        Ok(found.map(|update| Arc::new(Published(update)) as Arc<dyn Release>))
    }
}

#[async_trait]
impl Release for Published {
    fn announced(&self) -> Available {
        Available { version: self.0.version.clone(), published: self.0.date.map(|date| date.unix_timestamp() * 1000) }
    }

    async fn download(&self, received: &mut (dyn FnMut(u64, Option<u64>) + Send)) -> Result<Vec<u8>, DownloadFailed> {
        self.0.download(|part, total| received(part as u64, total), || {}).await.map_err(download_failure)
    }

    /// Off the executor: the install waits for the system, on Ubuntu for the administrator password.
    async fn install(&self, installer: Arc<Vec<u8>>) -> Result<(), InstallFailed> {
        let update = self.0.clone();
        let installed = tokio::task::spawn_blocking(move || update.install(installer.as_slice())).await;
        installed.map_err(|join| InstallFailed::Other(join.to_string()))?.map_err(install_failure)
    }
}

fn check_failure(error: Error) -> CheckFailed {
    match error {
        Error::TargetNotFound(_) | Error::TargetsNotFound(_) => CheckFailed::NoInstaller,
        // GitHub answered, with an error status: no release is published, or its `latest.json` is
        // missing.
        Error::ReleaseNotFound => CheckFailed::NoRelease,
        other => CheckFailed::Other(other.to_string()),
    }
}

/// Whatever is not the network is the signature, the key or the version signed.
fn download_failure(error: Error) -> DownloadFailed {
    match error {
        Error::Reqwest(_) | Error::Network(_) | Error::Io(_) => DownloadFailed::OnTheWay(error.to_string()),
        _ => DownloadFailed::NotVerified,
    }
}

fn install_failure(error: Error) -> InstallFailed {
    match error {
        Error::AuthenticationFailed | Error::DebInstallFailed | Error::PackageInstallFailed => InstallFailed::Refused,
        Error::Minisign(_) | Error::MissingSignedVersion => InstallFailed::NotVerified,
        other => InstallFailed::Other(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_installer_has_the_name_of_the_release() {
        assert_eq!(installer(Some(&BundleType::Deb)), Some("deb"));
        assert_eq!(installer(Some(&BundleType::AppImage)), Some("appimage"));
        assert_eq!(installer(Some(&BundleType::Nsis)), Some("nsis"));
        assert_eq!(installer(None), None);
        // An installer Ramure does not publish.
        assert_eq!(installer(Some(&BundleType::Msi)), None);
    }

    #[test]
    fn a_check_that_fails_says_what_to_do() {
        assert_eq!(check_failure(Error::Network("dns error".into())), CheckFailed::Other("`dns error`".into()));
        // GitHub answered, but gave no version to read: the connection is not at fault.
        assert_eq!(check_failure(Error::ReleaseNotFound), CheckFailed::NoRelease);
        // The release is there, its installer for this system is not.
        assert_eq!(check_failure(Error::TargetsNotFound(vec!["linux-x86_64-deb".into(), "linux-x86_64".into()])), CheckFailed::NoInstaller);
    }

    #[test]
    fn a_download_fails_on_the_way_or_at_its_verification() {
        let cut = download_failure(Error::Network("Download request failed with status: 502".into()));
        assert_eq!(cut, DownloadFailed::OnTheWay("`Download request failed with status: 502`".into()));
        assert_eq!(download_failure(Error::MissingSignedVersion), DownloadFailed::NotVerified);
        // The same at the install, where the signature is checked once more.
        assert_eq!(install_failure(Error::MissingSignedVersion), InstallFailed::NotVerified);
    }

    #[test]
    fn an_install_that_fails_leaves_ramure_unchanged() {
        for refused in [Error::AuthenticationFailed, Error::PackageInstallFailed, Error::DebInstallFailed] {
            assert_eq!(install_failure(refused), InstallFailed::Refused);
        }
        assert_eq!(install_failure(Error::TempDirNotFound), InstallFailed::Other("failed to create temporary directory".into()));
    }
}
