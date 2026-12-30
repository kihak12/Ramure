//! Fetching, pulling and pushing.

use ramure_domain::git::model::operations::PullMode;
use ramure_domain::git::ports::secondary::Remotes;

use super::Repo;
use super::run::{ENGLISH, Opts, report};

impl Remotes for Repo {
    fn fetch(&self) -> Result<String, String> {
        self.say(&["fetch", "--all", "--prune"])
    }

    fn pull(&self, mode: PullMode) -> Result<String, String> {
        let flag = match mode {
            PullMode::FastForward => "--ff-only",
            PullMode::Rebase => "--rebase",
            PullMode::Merge => "--no-rebase",
        };
        self.say(&["pull", flag])
    }

    fn push(&self, force: bool, publish_on: Option<&str>) -> Result<String, String> {
        let mut args = vec!["push"];
        if force {
            // Unlike `--force`, it refuses to overwrite remote work that has not been fetched yet.
            args.push("--force-with-lease");
        }
        if let Some(remote) = publish_on {
            args.extend(["-u", remote, "HEAD"]);
        }
        // In English: the interface reads “(non-fast-forward)” in a refused push, the branch
        // and its remote counterpart having diverged after a rebase or an amend, to offer a
        // force push (src/domain/git/use_cases/changes.ts, `rejection`).
        self.step_with(&args, Opts { envs: &ENGLISH, ..Opts::default() }).map(|out| report(&out))
    }

    fn delete_remote_branch(&self, remote: &str, branch: &str) -> Result<String, String> {
        self.say(&["push", remote, "--delete", branch])
    }

    fn push_tag(&self, remote: &str, name: &str) -> Result<String, String> {
        self.say(&["push", remote, &format!("refs/tags/{name}")])
    }

    fn delete_remote_tag(&self, remote: &str, name: &str) -> Result<String, String> {
        self.say(&["push", remote, "--delete", &format!("refs/tags/{name}")])
    }
}

#[cfg(test)]
mod tests {
    use crate::secondary::git_cli::scratch::{Scratch, changing, reading, strings};
    use ramure_domain::git::ports::primary::{ChangeRepository, ReadRepository};

    #[test]
    fn push_pull_and_fetch_between_clones() {
        let origin = Scratch::new("origin");
        origin.git(&["config", "receive.denyCurrentBranch", "ignore"]);
        origin.commit("a.txt", "one\n", "init");

        let clone = Scratch::new("clone");
        clone.git(&["remote", "add", "origin", origin.0.to_str().unwrap()]);
        clone.git(&["pull", "-q", "origin", "main"]);
        let git = changing();
        let status = || reading().status(&clone.at()).unwrap().data;
        let sync = |action: &str, mode: Option<&str>| git.sync(&clone.at(), action, mode);

        // Branch without an upstream: the first push publishes it and links it.
        clone.git(&["checkout", "-q", "-b", "topic"]);
        clone.write("b.txt", "two\n");
        git.stage(&clone.at(), &strings(&["b.txt"])).unwrap();
        git.commit(&clone.at(), "add b", false).unwrap();
        assert!(status().upstream.is_none());
        sync("push", None).unwrap();
        let s = status();
        assert_eq!(s.upstream.as_deref(), Some("origin/topic"));
        assert_eq!((s.ahead, s.behind), (0, 0));
        assert_eq!(origin.git(&["log", "-1", "--format=%s", "topic"]), "add b");

        // A commit arrives on the remote side: fetch reports it, pull brings it in.
        origin.git(&["checkout", "-q", "topic"]);
        origin.commit("c.txt", "three\n", "remote");
        sync("fetch", None).unwrap();
        assert_eq!(status().behind, 1);
        sync("pull", None).unwrap();
        assert_eq!(status().behind, 0);
        assert!(clone.0.join("c.txt").exists());

        assert!(sync("rebase", None).is_err());

        // Amend then force push: the plain push is refused, the forced one goes through.
        assert_eq!(reading().last_message(&clone.at()).unwrap().data, "remote");
        clone.write("c.txt", "three, fixed\n");
        git.stage(&clone.at(), &strings(&["c.txt"])).unwrap();
        git.commit(&clone.at(), "remote, fixed", true).unwrap();
        let refused = sync("push", None).unwrap_err().message;
        assert!(refused.contains("(non-fast-forward)"), "{refused}");
        sync("push-force", None).unwrap();
        assert_eq!(origin.git(&["log", "-1", "--format=%s", "topic"]), "remote, fixed");
    }
}
