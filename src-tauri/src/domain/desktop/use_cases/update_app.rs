use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tokio::sync::oneshot;

use crate::desktop::model::update::{Available, Failure, Progress, ThisCopy, UpdateInfo};
use crate::desktop::ports::primary::UpdateApp;
use crate::desktop::ports::secondary::{Release, Releases};

pub struct Updating {
    releases: Arc<dyn Releases>,
    copy: ThisCopy,
    /// The version found by the last check.
    found: Mutex<Option<Arc<dyn Release>>>,
    /// Its installer, once downloaded and verified.
    ready: Mutex<Option<Arc<Vec<u8>>>>,
    /// Stops the download in progress.
    cancel: Mutex<Option<oneshot::Sender<()>>>,
}

impl Updating {
    pub fn new(releases: Arc<dyn Releases>, copy: ThisCopy) -> Self {
        Updating { releases, copy, found: Mutex::default(), ready: Mutex::default(), cancel: Mutex::default() }
    }

    fn found(&self) -> Result<Arc<dyn Release>, Failure> {
        self.found.lock().unwrap().clone().ok_or_else(Failure::nothing_found)
    }
}

#[async_trait]
impl UpdateApp for Updating {
    fn info(&self) -> UpdateInfo {
        UpdateInfo { version: self.copy.version.clone(), can_update: self.copy.can_update(), installer: self.copy.installer }
    }

    async fn check(&self) -> Result<Option<Available>, Failure> {
        let found = self.releases.newer().await?;
        let available = found.as_ref().map(|release| release.announced());
        let mut known = self.found.lock().unwrap();
        // The same version, already downloaded, stays ready; another one starts over.
        if known.as_ref().map(|release| release.announced().version) != available.as_ref().map(|a| a.version.clone()) {
            *self.ready.lock().unwrap() = None;
        }
        *known = found;
        Ok(available)
    }

    async fn download(&self, report: &mut (dyn FnMut(Progress) + Send)) -> Result<bool, Failure> {
        let release = self.found()?;
        let (cancel, canceled) = oneshot::channel();
        *self.cancel.lock().unwrap() = Some(cancel);
        let (mut done, mut total) = (0, None);
        let mut received = |part, size| {
            done += part;
            total = size;
            report(Progress { done, total, verifying: false });
        };
        let result = tokio::select! {
            result = release.download(&mut received) => Some(result),
            // Only a cancel: another download that starts drops this sender.
            Ok(()) = canceled => None,
        };
        *self.cancel.lock().unwrap() = None;
        let Some(result) = result else { return Ok(false) };
        let installer = result?;
        report(Progress { done: installer.len() as u64, total, verifying: true });
        *self.ready.lock().unwrap() = Some(Arc::new(installer));
        Ok(true)
    }

    fn cancel(&self) {
        if let Some(download) = self.cancel.lock().unwrap().take() {
            let _ = download.send(());
        }
    }

    async fn install(&self) -> Result<(), Failure> {
        let release = self.found()?;
        // Taken: a second click does not start a second installer.
        let installer = self.ready.lock().unwrap().take().ok_or_else(Failure::not_downloaded)?;
        release.install(installer.clone()).await.map_err(|why| {
            let failure = Failure::from(why);
            // What did not pass verification is dropped; anything else can be tried again.
            if !failure.discarded {
                *self.ready.lock().unwrap() = Some(installer);
            }
            failure
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::model::update::{CheckFailed, DownloadFailed, InstallFailed};
    use crate::memory::desktop::{MemoryRelease, MemoryReleases};

    fn updating(last: Option<MemoryRelease>) -> (Updating, Arc<MemoryReleases>) {
        let releases = Arc::new(MemoryReleases::default());
        releases.publish(last);
        let copy = ThisCopy { version: "0.7.0".into(), development: false, installer: Some("nsis"), public_key: "key".into() };
        (Updating::new(releases.clone(), copy), releases)
    }

    async fn download(updating: &Updating) -> (Result<bool, Failure>, Vec<Progress>) {
        let mut reports = Vec::new();
        let result = updating.download(&mut |progress| reports.push(progress)).await;
        (result, reports)
    }

    #[test]
    fn the_settings_show_the_version_that_runs() {
        let (updating, _) = updating(None);
        assert_eq!(updating.info(), UpdateInfo { version: "0.7.0".into(), can_update: true, installer: Some("nsis") });
    }

    #[tokio::test]
    async fn a_newer_version_is_checked_downloaded_then_installed() {
        let (updating, releases) = updating(Some(MemoryRelease::of("0.8.0")));
        assert_eq!(updating.check().await, Ok(Some(Available { version: "0.8.0".into(), published: Some(1000) })));
        let progress = |done, verifying| Progress { done, total: Some(6), verifying };
        // "installer" comes in two parts of three bytes.
        assert_eq!(download(&updating).await, (Ok(true), vec![progress(3, false), progress(6, false), progress(6, true)]));
        assert_eq!(updating.install().await, Ok(()));
        assert_eq!(releases.asked(), ["download 0.8.0", "install 0.8.0: setup!"]);
    }

    #[tokio::test]
    async fn nothing_is_downloaded_nor_installed_before_the_step_that_leads_to_it() {
        let (updating, releases) = updating(None);
        assert_eq!(updating.check().await, Ok(None));
        assert_eq!(download(&updating).await, (Err(Failure::nothing_found()), vec![]));
        assert_eq!(updating.install().await, Err(Failure::nothing_found()));
        releases.publish(Some(MemoryRelease::of("0.8.0")));
        updating.check().await.unwrap();
        assert_eq!(updating.install().await, Err(Failure::not_downloaded()));
        assert!(releases.asked().is_empty());
    }

    #[tokio::test]
    async fn a_check_that_fails_keeps_what_was_found() {
        let (updating, releases) = updating(Some(MemoryRelease::of("0.8.0")));
        updating.check().await.unwrap();
        download(&updating).await.0.unwrap();
        releases.fail(CheckFailed::NoRelease);
        assert_eq!(updating.check().await, Err(CheckFailed::NoRelease.into()));
        assert_eq!(updating.install().await, Ok(()));
    }

    #[tokio::test]
    async fn the_same_version_stays_ready_and_another_one_starts_over() {
        let (updating, releases) = updating(Some(MemoryRelease::of("0.8.0")));
        updating.check().await.unwrap();
        download(&updating).await.0.unwrap();
        updating.check().await.unwrap();
        assert!(updating.ready.lock().unwrap().is_some());
        for next in [Some(MemoryRelease::of("0.9.0")), None] {
            *updating.ready.lock().unwrap() = Some(Arc::default());
            releases.publish(next);
            updating.check().await.unwrap();
            assert!(updating.ready.lock().unwrap().is_none());
        }
    }

    #[tokio::test]
    async fn a_download_that_is_canceled_leaves_nothing() {
        let (updating, _) = updating(Some(MemoryRelease { endless: true, ..MemoryRelease::of("0.8.0") }));
        updating.check().await.unwrap();
        // Nothing to cancel yet.
        updating.cancel();
        let mut parts = 0;
        let mut cancel = |_| {
            parts += 1;
            updating.cancel();
        };
        assert_eq!(updating.download(&mut cancel).await, Ok(false));
        assert_eq!(parts, 1);
        assert_eq!(updating.install().await, Err(Failure::not_downloaded()));
    }

    #[tokio::test]
    async fn a_second_download_does_not_cancel_the_first() {
        let (updating, _) = updating(Some(MemoryRelease { slow: true, ..MemoryRelease::of("0.8.0") }));
        updating.check().await.unwrap();
        let (one, two) = tokio::join!(download(&updating), download(&updating));
        assert_eq!((one.0, two.0), (Ok(true), Ok(true)));
    }

    #[tokio::test]
    async fn a_download_that_fails_is_not_ready() {
        for why in [DownloadFailed::OnTheWay("502".into()), DownloadFailed::NotVerified] {
            let (updating, _) = updating(Some(MemoryRelease { downloaded: Err(why.clone()), ..MemoryRelease::of("0.8.0") }));
            updating.check().await.unwrap();
            assert_eq!(download(&updating).await.0, Err(why.into()));
            assert_eq!(updating.install().await, Err(Failure::not_downloaded()));
        }
    }

    #[tokio::test]
    async fn an_install_that_fails_can_be_tried_again_unless_the_download_was_forged() {
        for (why, again) in [
            (InstallFailed::Refused, InstallFailed::Refused.into()),
            (InstallFailed::Other("disk full".into()), InstallFailed::Other("disk full".into()).into()),
            (InstallFailed::NotVerified, Failure::not_downloaded()),
        ] {
            let (updating, _) = updating(Some(MemoryRelease { installed: Err(why.clone()), ..MemoryRelease::of("0.8.0") }));
            updating.check().await.unwrap();
            download(&updating).await.0.unwrap();
            assert_eq!(updating.install().await, Err(why.into()));
            assert_eq!(updating.install().await, Err(again));
        }
    }
}
