//! A script that a test writes, then starts.

use std::path::Path;
use std::process::Command;

/// Writes a script of `sh` at `path`, which can be started at once: `body` is what it runs.
///
/// Another program writes it, not the tests themselves. A program that another test starts at the
/// same moment holds, for an instant, every file open in this process: the script would still be
/// open for writing, and Linux refuses to start such a file ("Text file busy").
pub fn write_script(path: &Path, body: &str) {
    let written = Command::new("/bin/sh")
        .args(["-c", r#"printf '#!/bin/sh\n%s\n' "$2" > "$1" && chmod 755 "$1""#, "sh"])
        .arg(path)
        .arg(body)
        .status()
        .unwrap();
    assert!(written.success(), "{} could not be written: {written}", path.display());
}
