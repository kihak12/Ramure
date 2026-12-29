//! In-app updates (guidelines, 9.23): what is told of a newer version, of its download, and of what
//! failed. The messages are those the guidelines quote.

use serde::Serialize;

const NO_NETWORK: &str = "Ramure could not reach GitHub. Check your connection, then try again.";
const NO_RELEASE: &str = "No published version was found on GitHub. Try again later.";
const NO_INSTALLER: &str = "The new version has no installer for this system yet. Try again later.";
const DOWNLOAD_FAILED: &str = "The download failed. Check your connection, then try again.";
const NOT_VERIFIED: &str = "The download did not pass verification and was discarded. Try again.";
const NOT_INSTALLED: &str = "The update was not installed. Ramure is unchanged.";
const NO_PASSWORD: &str =
    "The update was not installed: Ubuntu did not get the administrator password, or refused the package. Ramure is unchanged.";
const NOTHING_FOUND: &str = "No version is waiting. Check for updates again.";
const NOT_DOWNLOADED: &str = "The update is not downloaded yet. Download it again.";

/// The copy of Ramure that runs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThisCopy {
    pub version: String,
    /// A build for development.
    pub development: bool,
    /// The installer it came from, by the name the release gives it; none for a copy built from the
    /// sources, or for an installer that Ramure does not publish.
    pub installer: Option<&'static str>,
    /// The public key that the releases are verified with.
    pub public_key: String,
}

impl ThisCopy {
    /// A copy can update itself when it came from an installer of a release, and when the releases
    /// can be verified. A copy built from the sources has no installer; a development build never
    /// updates.
    pub fn can_update(&self) -> bool {
        !self.development && self.installer.is_some() && !self.public_key.trim().is_empty()
    }
}

/// What the settings show before any check.
#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    /// The version that runs.
    pub version: String,
    /// False for a copy built from the sources: nothing can replace it.
    pub can_update: bool,
    /// How this copy was installed: what the system will do at the install.
    pub installer: Option<&'static str>,
}

/// A newer version, as the release announces it.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Available {
    pub version: String,
    /// When it was published, in milliseconds since the epoch, when the release says it.
    pub published: Option<i64>,
}

/// The progress of a download. `total` is missing when the server does not give the size.
#[derive(Serialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub done: u64,
    pub total: Option<u64>,
    /// Everything was received: the signature is being checked.
    pub verifying: bool,
}

/// Why a step failed: what happened and what to do, then the reason of the system as it is.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Failure {
    pub message: String,
    pub reason: Option<String>,
    /// The download is gone: the version is available again, not ready.
    pub discarded: bool,
}

impl Failure {
    fn new(message: &str, reason: Option<String>) -> Self {
        Self { message: message.into(), reason, discarded: false }
    }

    /// The download did not pass verification: it is not kept.
    fn not_verified() -> Self {
        Self { message: NOT_VERIFIED.into(), reason: None, discarded: true }
    }

    /// No check found a version to download or to install.
    pub fn nothing_found() -> Self {
        Self::new(NOTHING_FOUND, None)
    }

    pub fn not_downloaded() -> Self {
        Self::new(NOT_DOWNLOADED, None)
    }
}

/// Why a check gave no answer.
#[derive(Clone, Debug, PartialEq)]
pub enum CheckFailed {
    /// The release exists, but not for this system: its installers are still being built.
    NoInstaller,
    /// GitHub answered that no release is published. The connection is not at fault, and the reason
    /// of the library adds nothing.
    NoRelease,
    /// Anything else, with its reason.
    Other(String),
}

/// Why a download gave nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum DownloadFailed {
    /// On the way, with the reason.
    OnTheWay(String),
    /// At its verification: the reason would only name the internals.
    NotVerified,
}

/// Why a version was not installed.
#[derive(Clone, Debug, PartialEq)]
pub enum InstallFailed {
    /// The system did not get the password of an administrator, or refused the package.
    Refused,
    /// What was downloaded is verified once more before the install.
    NotVerified,
    /// Anything else, with its reason.
    Other(String),
}

impl From<CheckFailed> for Failure {
    fn from(why: CheckFailed) -> Self {
        match why {
            CheckFailed::NoInstaller => Failure::new(NO_INSTALLER, None),
            CheckFailed::NoRelease => Failure::new(NO_RELEASE, None),
            CheckFailed::Other(reason) => Failure::new(NO_NETWORK, Some(reason)),
        }
    }
}

impl From<DownloadFailed> for Failure {
    fn from(why: DownloadFailed) -> Self {
        match why {
            DownloadFailed::OnTheWay(reason) => Failure::new(DOWNLOAD_FAILED, Some(reason)),
            DownloadFailed::NotVerified => Failure::not_verified(),
        }
    }
}

impl From<InstallFailed> for Failure {
    fn from(why: InstallFailed) -> Self {
        match why {
            InstallFailed::Refused => Failure::new(NO_PASSWORD, None),
            InstallFailed::NotVerified => Failure::not_verified(),
            InstallFailed::Other(reason) => Failure::new(NOT_INSTALLED, Some(reason)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_installed_copy_with_a_key_can_update() {
        let installed = ThisCopy { version: "0.7.0".into(), development: false, installer: Some("deb"), public_key: "key".into() };
        assert!(installed.can_update());
        // Built from the sources, or by an installer Ramure does not publish.
        assert!(!ThisCopy { installer: None, ..installed.clone() }.can_update());
        // A development build never updates.
        assert!(!ThisCopy { development: true, ..installed.clone() }.can_update());
        // Without the public key, a release cannot be verified.
        for key in ["", "  "] {
            assert!(!ThisCopy { public_key: key.into(), ..installed.clone() }.can_update());
        }
    }

    #[test]
    fn a_failure_says_what_to_do() {
        let said = |failure: Failure| (failure.message, failure.reason, failure.discarded);
        let reason = || "dns error".to_string();
        for (failure, message, why, discarded) in [
            (CheckFailed::Other(reason()).into(), "Ramure could not reach GitHub. Check your connection, then try again.", Some(reason()), false),
            (CheckFailed::NoRelease.into(), "No published version was found on GitHub. Try again later.", None, false),
            (CheckFailed::NoInstaller.into(), "The new version has no installer for this system yet. Try again later.", None, false),
            (DownloadFailed::OnTheWay(reason()).into(), "The download failed. Check your connection, then try again.", Some(reason()), false),
            // It is not kept: the version is available again, not ready.
            (DownloadFailed::NotVerified.into(), "The download did not pass verification and was discarded. Try again.", None, true),
            (InstallFailed::NotVerified.into(), "The download did not pass verification and was discarded. Try again.", None, true),
            (
                InstallFailed::Refused.into(),
                "The update was not installed: Ubuntu did not get the administrator password, or refused the package. Ramure is unchanged.",
                None,
                false,
            ),
            (InstallFailed::Other(reason()).into(), "The update was not installed. Ramure is unchanged.", Some(reason()), false),
            (Failure::nothing_found(), "No version is waiting. Check for updates again.", None, false),
            (Failure::not_downloaded(), "The update is not downloaded yet. Download it again.", None, false),
        ] {
            assert_eq!(said(failure), (message.to_string(), why, discarded));
        }
    }
}
