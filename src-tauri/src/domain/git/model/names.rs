//! The names that come from outside. None may pass for an option of git: they are checked before
//! anything is run.

/// A name given by the user (branch, tag, commit) must never be able to pass for an option of
/// git.
pub fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.starts_with('-') || name.chars().any(char::is_control) {
        Err(format!("Invalid name: “{name}”. A name cannot be empty, start with “-” or contain control characters."))
    } else {
        Ok(())
    }
}

/// A commit hash holds only hexadecimal digits: nothing that could pass for an option of git.
pub fn check_sha(sha: &str) -> Result<(), String> {
    if (4..=64).contains(&sha.len()) && sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(format!("Invalid commit SHA: “{sha}”. A SHA holds 4 to 64 hexadecimal digits."))
    }
}

/// `origin/feat/x` → (`origin`, `feat/x`).
pub fn split_remote(name: &str) -> Result<(&str, &str), String> {
    name.split_once('/')
        .filter(|(remote, branch)| !remote.is_empty() && !branch.is_empty())
        .ok_or_else(|| format!("Invalid remote branch: “{name}”. Name a remote and a branch, as in “origin/main”."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn option_like_names_are_refused() {
        assert!(check_name("feat/x").is_ok());
        assert!(check_name("--force").is_err());
        assert!(check_name("").is_err());
        assert!(check_name("a\nb").is_err());
    }

    #[test]
    fn sha_must_be_hexadecimal() {
        assert!(check_sha("959c37f").is_ok());
        assert!(check_sha("--output=x").is_err());
        assert!(check_sha("").is_err());
    }

    #[test]
    fn a_remote_branch_names_its_remote() {
        assert_eq!(split_remote("origin/feat/x"), Ok(("origin", "feat/x")));
        assert!(split_remote("main").is_err());
        assert!(split_remote("origin/").is_err());
    }
}
