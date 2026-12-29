//! The address of a repository to clone.

/// Hides the user name and the password of a URL (`https://me:secret@host/…`), so that the
/// command log never keeps them.
pub fn redact(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else { return url.to_string() };
    let authority_end = rest.find('/').unwrap_or(rest.len());
    match rest[..authority_end].rfind('@') {
        Some(at) => format!("{scheme}://***@{}", &rest[at + 1..]),
        None => url.to_string(),
    }
}

/// Folder name suggested for a URL: `https://host/me/project.git` → `project`.
/// The interface applies the same rule (`folderName` in `CloneDialog.svelte`).
#[cfg(test)]
pub fn folder_name(url: &str) -> String {
    let trimmed = url.trim().trim_end_matches(['/', '\\']);
    let last = trimmed.rsplit(['/', '\\', ':']).next().unwrap_or("");
    last.strip_suffix(".git").unwrap_or(last).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_never_reach_the_command_log() {
        assert_eq!(redact("https://me:secret@example.org/a/b.git"), "https://***@example.org/a/b.git");
        assert_eq!(redact("https://token@example.org/a/b.git"), "https://***@example.org/a/b.git");
        assert_eq!(redact("https://example.org/a/b@c.git"), "https://example.org/a/b@c.git");
        assert_eq!(redact("git@example.org:a/b.git"), "git@example.org:a/b.git");
    }

    #[test]
    fn folder_names_come_from_the_address() {
        assert_eq!(folder_name("https://example.org/me/project.git"), "project");
        assert_eq!(folder_name("git@example.org:me/project.git"), "project");
        assert_eq!(folder_name("https://example.org/me/project/"), "project");
        assert_eq!(folder_name("/srv/repos/tool"), "tool");
        assert_eq!(folder_name("C:\\repos\\tool.git"), "tool");
    }
}
