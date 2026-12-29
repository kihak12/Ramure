//! `ramure --sequence-editor <list> <file>`: during an interactive rebase, git runs Ramure again as
//! its “sequence editor”. We replace its list with ours and hand back control, without opening a
//! window.

/// The exit code, or none when Ramure was not started for this.
pub fn run(args: &[String]) -> Option<i32> {
    let [_, option, list, file] = args else { return None };
    if option != "--sequence-editor" {
        return None;
    }
    match std::fs::copy(list, file) {
        Ok(_) => Some(0),
        Err(e) => {
            eprintln!("ramure: could not write the rebase list: {e}");
            Some(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|a| a.to_string()).collect()
    }

    #[test]
    fn the_list_of_git_is_replaced_by_ours() {
        let dir = std::env::temp_dir().join(format!("ramure-sequence-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = |name: &str| dir.join(name).to_string_lossy().to_string();
        std::fs::write(path("ours"), "drop 1234567\n").unwrap();
        std::fs::write(path("git"), "pick 1234567\n").unwrap();
        assert_eq!(run(&args(&["ramure", "--sequence-editor", &path("ours"), &path("git")])), Some(0));
        assert_eq!(std::fs::read_to_string(path("git")).unwrap(), "drop 1234567\n");
        assert_eq!(run(&args(&["ramure", "--sequence-editor", &path("nothing"), &path("git")])), Some(1));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_window_opens_without_the_option() {
        assert_eq!(run(&args(&["ramure"])), None);
        assert_eq!(run(&args(&["ramure", "--sequence-editor", "list"])), None);
        assert_eq!(run(&args(&["ramure", "--other", "list", "file"])), None);
    }
}
