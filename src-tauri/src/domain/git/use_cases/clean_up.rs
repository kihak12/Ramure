//! Cleaning up the local branches whose work has landed in main (guidelines, 9.30): the deletion of
//! those the user checked, in one action. What each one holds that main does not is read before, by
//! `audit_branches`.

use crate::git::model::audit::{Cleaned, Kept};
use crate::git::model::names::check_name;
use crate::git::model::undo::DeletedBranch;
use crate::git::ports::secondary::Repository;

/// Deletes the branches, each one only if it is still at the commit that the audit read.
pub fn delete(repo: &dyn Repository, branches: &[DeletedBranch]) -> Result<Cleaned, String> {
    for branch in branches {
        check_name(&branch.name)?;
    }
    let current = repo.current_branch();
    let mut cleaned = Cleaned { deleted: Vec::new(), kept: Vec::new() };
    for branch in branches {
        let name = &branch.name;
        let deleted = if repo.branch_commit(name).as_ref() != Some(&branch.sha) {
            Err(format!("{name} has moved since: kept."))
        } else if current.as_ref() == Some(name) {
            Err(format!("{name} is the current branch: kept."))
        } else {
            // The audit has checked what git cannot see after a squash merge: the deletion is forced.
            repo.delete_branch(name, true).map_err(|e| format!("{name}: {e}"))
        };
        match deleted {
            Ok(_) => cleaned.deleted.push(branch.clone()),
            Err(why) => cleaned.kept.push(Kept { name: name.clone(), why }),
        }
    }
    Ok(cleaned)
}

#[cfg(test)]
mod tests {
    use super::super::change_repository::tests::{SHOP, changing};
    use super::*;
    use crate::git::ports::primary::ChangeRepository;
    use crate::memory::git::{MemoryRepo, asked, branch};

    fn chosen(name: &str, sha: &str) -> DeletedBranch {
        DeletedBranch { name: name.into(), sha: sha.into(), upstream: Some(format!("origin/{name}")) }
    }

    #[test]
    fn a_branch_that_is_not_as_the_audit_read_it_is_kept() {
        let git = changing(MemoryRepo {
            branch: Some("main".into()),
            locals: vec![branch("main", "a1"), branch("login", "b1"), branch("spike", "b2"), branch("used", "b3")],
            refuses: vec![("delete_branch used", "error: checked out at '../hotfix'")],
            ..MemoryRepo::default()
        });
        let all = [chosen("login", "b1"), chosen("spike", "b1"), chosen("gone", "b1"), chosen("main", "a1"), chosen("used", "b3")];
        let cleaned = git.delete_branches(SHOP, &all);
        assert_eq!(asked(&cleaned), ["delete_branch login true", "delete_branch used true"]);
        let cleaned = cleaned.unwrap().data;
        assert_eq!(cleaned.deleted, [chosen("login", "b1")], "with what brings it back");
        let kept: Vec<&str> = cleaned.kept.iter().map(|kept| kept.why.as_str()).collect();
        assert_eq!(kept, [
            "spike has moved since: kept.",
            "gone has moved since: kept.",
            "main is the current branch: kept.",
            "used: error: checked out at '../hotfix'",
        ]);
    }

    #[test]
    fn no_branch_is_deleted_when_a_name_makes_no_sense() {
        let git = changing(MemoryRepo { locals: vec![branch("login", "b1")], ..MemoryRepo::default() });
        let refused = git.delete_branches(SHOP, &[chosen("login", "b1"), chosen("--all", "b1")]);
        assert!(asked(&refused).is_empty() && refused.is_err());
    }
}
