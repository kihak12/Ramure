//! The IDEs found on the computer, and opening the folder of a repository in one (guidelines, 9.2
//! and 9.18, "IDE"). Ramure looks for the IDEs of a known list: on Linux in the applications of
//! the system (`.desktop` files, snap and flatpak included), in the scripts of JetBrains Toolbox
//! and in the `PATH`; on Windows in their usual folders, the scripts of JetBrains Toolbox and the
//! `PATH`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};

/// The place of the folder among the arguments of an IDE: `%F` or `%U` of a `.desktop` file.
pub const FOLDER: &str = "{folder}";

/// An IDE that can be opened.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ide {
    /// Its key, the same from one launch to the next: "webstorm"; a program added by hand is
    /// keyed by its path.
    pub id: String,
    /// Its full name, in the settings and the menu: "WebStorm", "Visual Studio Code".
    pub name: String,
    /// Its short name, the label of the toolbar: "WebStorm", "VS Code".
    pub short: String,
    /// The program and its arguments; one of them is `FOLDER`.
    pub command: Vec<String>,
    /// Where it was found, as the settings show it.
    pub path: String,
    /// Its own icon, read from the system, as a `data:` URL; none when it is not found, and the
    /// angle brackets of Ramure stand for it (guidelines, 7).
    pub icon: Option<String>,
}

/// An IDE of the known list.
struct Known {
    id: &'static str,
    name: &'static str,
    short: &'static str,
    /// Its commands, in the `PATH` and in the scripts of JetBrains Toolbox.
    commands: &'static [&'static str],
    /// The names of its `.desktop` files, without the extension; "jetbrains-webstorm" also
    /// matches "jetbrains-webstorm-<hash>", written by JetBrains Toolbox.
    desktop: &'static [&'static str],
    /// Its usual places on Windows, a variable first; a `*` in a part matches any folder there,
    /// the last by name winning (the newest version).
    windows: &'static [&'static [&'static str]],
}

const fn jetbrains(id: &'static str, name: &'static str, short: &'static str, commands: &'static [&'static str], desktop: &'static [&'static str], windows: &'static [&'static [&'static str]]) -> Known {
    Known { id, name, short, commands, desktop, windows }
}

const KNOWN: &[Known] = &[
    Known {
        id: "code",
        name: "Visual Studio Code",
        short: "VS Code",
        commands: &["code"],
        desktop: &["code", "code_code", "com.visualstudio.code", "visual-studio-code"],
        windows: &[&["LOCALAPPDATA", "Programs", "Microsoft VS Code", "Code.exe"], &["ProgramFiles", "Microsoft VS Code", "Code.exe"]],
    },
    Known {
        id: "code-insiders",
        name: "Visual Studio Code Insiders",
        short: "VS Code Insiders",
        commands: &["code-insiders"],
        desktop: &["code-insiders", "code-insiders_code-insiders", "com.visualstudio.code.insiders"],
        windows: &[&["LOCALAPPDATA", "Programs", "Microsoft VS Code Insiders", "Code - Insiders.exe"], &["ProgramFiles", "Microsoft VS Code Insiders", "Code - Insiders.exe"]],
    },
    Known {
        id: "codium",
        name: "VSCodium",
        short: "VSCodium",
        commands: &["codium"],
        desktop: &["codium", "codium_codium", "com.vscodium.codium"],
        windows: &[&["LOCALAPPDATA", "Programs", "VSCodium", "VSCodium.exe"], &["ProgramFiles", "VSCodium", "VSCodium.exe"]],
    },
    Known { id: "cursor", name: "Cursor", short: "Cursor", commands: &["cursor"], desktop: &["cursor", "co.anysphere.cursor"], windows: &[&["LOCALAPPDATA", "Programs", "cursor", "Cursor.exe"]] },
    Known { id: "windsurf", name: "Windsurf", short: "Windsurf", commands: &["windsurf"], desktop: &["windsurf"], windows: &[&["LOCALAPPDATA", "Programs", "Windsurf", "Windsurf.exe"]] },
    Known { id: "zed", name: "Zed", short: "Zed", commands: &["zed", "zeditor"], desktop: &["dev.zed.Zed", "zed"], windows: &[&["LOCALAPPDATA", "Programs", "Zed", "Zed.exe"]] },
    Known {
        id: "sublime",
        name: "Sublime Text",
        short: "Sublime",
        commands: &["subl"],
        desktop: &["sublime_text", "sublime-text_subl", "com.sublimetext.three"],
        windows: &[&["ProgramFiles", "Sublime Text", "sublime_text.exe"], &["ProgramFiles", "Sublime Text 3", "sublime_text.exe"]],
    },
    jetbrains(
        "idea",
        "IntelliJ IDEA",
        "IntelliJ",
        &["idea", "intellij-idea-ultimate", "intellij-idea-community"],
        &["jetbrains-idea", "jetbrains-idea-ce", "intellij-idea-ultimate_intellij-idea-ultimate", "intellij-idea-community_intellij-idea-community", "com.jetbrains.IntelliJ-IDEA-Ultimate", "com.jetbrains.IntelliJ-IDEA-Community"],
        &[&["ProgramFiles", "JetBrains", "IntelliJ IDEA*", "bin", "idea64.exe"], &["LOCALAPPDATA", "Programs", "IntelliJ IDEA*", "bin", "idea64.exe"]],
    ),
    jetbrains(
        "webstorm",
        "WebStorm",
        "WebStorm",
        &["webstorm"],
        &["jetbrains-webstorm", "webstorm_webstorm", "com.jetbrains.WebStorm"],
        &[&["ProgramFiles", "JetBrains", "WebStorm*", "bin", "webstorm64.exe"], &["LOCALAPPDATA", "Programs", "WebStorm*", "bin", "webstorm64.exe"]],
    ),
    jetbrains(
        "pycharm",
        "PyCharm",
        "PyCharm",
        &["pycharm", "pycharm-professional", "pycharm-community", "charm"],
        &["jetbrains-pycharm", "jetbrains-pycharm-ce", "pycharm-professional_pycharm-professional", "pycharm-community_pycharm-community", "com.jetbrains.PyCharm-Professional", "com.jetbrains.PyCharm-Community"],
        &[&["ProgramFiles", "JetBrains", "PyCharm*", "bin", "pycharm64.exe"], &["LOCALAPPDATA", "Programs", "PyCharm*", "bin", "pycharm64.exe"]],
    ),
    jetbrains("phpstorm", "PhpStorm", "PhpStorm", &["phpstorm"], &["jetbrains-phpstorm", "phpstorm_phpstorm", "com.jetbrains.PhpStorm"], &[&["ProgramFiles", "JetBrains", "PhpStorm*", "bin", "phpstorm64.exe"], &["LOCALAPPDATA", "Programs", "PhpStorm*", "bin", "phpstorm64.exe"]]),
    jetbrains("goland", "GoLand", "GoLand", &["goland"], &["jetbrains-goland", "goland_goland", "com.jetbrains.GoLand"], &[&["ProgramFiles", "JetBrains", "GoLand*", "bin", "goland64.exe"], &["LOCALAPPDATA", "Programs", "GoLand*", "bin", "goland64.exe"]]),
    jetbrains("rider", "Rider", "Rider", &["rider"], &["jetbrains-rider", "rider_rider", "com.jetbrains.Rider"], &[&["ProgramFiles", "JetBrains", "JetBrains Rider*", "bin", "rider64.exe"], &["LOCALAPPDATA", "Programs", "Rider*", "bin", "rider64.exe"]]),
    jetbrains("clion", "CLion", "CLion", &["clion"], &["jetbrains-clion", "clion_clion", "com.jetbrains.CLion"], &[&["ProgramFiles", "JetBrains", "CLion*", "bin", "clion64.exe"], &["LOCALAPPDATA", "Programs", "CLion*", "bin", "clion64.exe"]]),
    jetbrains("rubymine", "RubyMine", "RubyMine", &["rubymine"], &["jetbrains-rubymine", "rubymine_rubymine", "com.jetbrains.RubyMine"], &[&["ProgramFiles", "JetBrains", "RubyMine*", "bin", "rubymine64.exe"], &["LOCALAPPDATA", "Programs", "RubyMine*", "bin", "rubymine64.exe"]]),
    jetbrains("rustrover", "RustRover", "RustRover", &["rustrover"], &["jetbrains-rustrover", "rustrover_rustrover", "com.jetbrains.RustRover"], &[&["ProgramFiles", "JetBrains", "RustRover*", "bin", "rustrover64.exe"], &["LOCALAPPDATA", "Programs", "RustRover*", "bin", "rustrover64.exe"]]),
    jetbrains("datagrip", "DataGrip", "DataGrip", &["datagrip"], &["jetbrains-datagrip", "datagrip_datagrip", "com.jetbrains.DataGrip"], &[&["ProgramFiles", "JetBrains", "DataGrip*", "bin", "datagrip64.exe"], &["LOCALAPPDATA", "Programs", "DataGrip*", "bin", "datagrip64.exe"]]),
    jetbrains(
        "android-studio",
        "Android Studio",
        "Android Studio",
        &["studio", "android-studio"],
        &["jetbrains-studio", "android-studio", "android-studio_android-studio", "com.google.AndroidStudio"],
        &[&["ProgramFiles", "Android", "Android Studio", "bin", "studio64.exe"], &["LOCALAPPDATA", "Programs", "Android Studio", "bin", "studio64.exe"]],
    ),
];

/// Where to look: the folders of the system, given rather than read so that the tests can make
/// their own.
pub struct Places {
    pub windows: bool,
    /// The folders that hold `applications/*.desktop` (Linux).
    pub data_dirs: Vec<PathBuf>,
    /// The scripts of JetBrains Toolbox.
    pub toolbox: Option<PathBuf>,
    /// The folders of the `PATH`.
    pub path: Vec<PathBuf>,
    /// The variables that start the Windows places: `LOCALAPPDATA`, `ProgramFiles`.
    pub vars: Vec<(String, PathBuf)>,
}

impl Places {
    /// The places of this computer.
    pub fn of_system() -> Places {
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
        let env_dir = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
        let mut data_dirs = Vec::new();
        if !cfg!(windows) {
            data_dirs.extend(env_dir("XDG_DATA_HOME").or_else(|| home.as_ref().map(|h| h.join(".local/share"))));
            let shared = std::env::var("XDG_DATA_DIRS").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
            data_dirs.extend(shared.split(':').filter(|d| !d.is_empty()).map(PathBuf::from));
            // Not always in XDG_DATA_DIRS: the applications of snap and flatpak.
            data_dirs.push(PathBuf::from("/var/lib/snapd/desktop"));
            data_dirs.push(PathBuf::from("/var/lib/flatpak/exports/share"));
            data_dirs.extend(home.as_ref().map(|h| h.join(".local/share/flatpak/exports/share")));
        }
        let toolbox = if cfg!(windows) { env_dir("LOCALAPPDATA").map(|d| d.join("JetBrains").join("Toolbox").join("scripts")) } else { home.as_ref().map(|h| h.join(".local/share/JetBrains/Toolbox/scripts")) };
        let path = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
        let vars = ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)"].iter().filter_map(|name| env_dir(name).map(|dir| (name.to_string(), dir))).collect();
        Places { windows: cfg!(windows), data_dirs, toolbox, path, vars }
    }
}

/// The IDEs found in `places`, in the order of the known list, each once.
pub fn find_all(places: &Places) -> Vec<Ide> {
    let desktops = if places.windows { Vec::new() } else { desktop_files(&places.data_dirs) };
    KNOWN.iter().filter_map(|known| find(known, places, &desktops)).collect()
}

fn ide(known: &Known, command: Vec<String>, path: String, icon: Option<String>) -> Ide {
    Ide { id: known.id.into(), name: known.name.into(), short: known.short.into(), command, path, icon }
}

fn find(known: &Known, places: &Places, desktops: &[(String, PathBuf)]) -> Option<Ide> {
    // The application of the system first: it says how it is started (a snap, a flatpak).
    for (stem, file) in desktops {
        if !known.desktop.iter().any(|name| stem == name || stem.strip_prefix(name).is_some_and(|rest| rest.starts_with('-'))) {
            continue;
        }
        let Some(entry) = read_desktop(file) else { continue };
        if let Some(command) = desktop_command(&entry.exec) {
            if runnable(&command[0], &places.path) {
                let path = command.iter().filter(|a| *a != FOLDER).cloned().collect::<Vec<_>>().join(" ");
                let icon = entry.icon.as_deref().and_then(|name| theme_icon(name, &places.data_dirs)).or_else(|| beside(Path::new(&command[0]), known.id));
                return Some(ide(known, command, path, icon));
            }
        }
    }
    if places.windows {
        for parts in known.windows {
            if let Some(found) = windows_place(parts, &places.vars) {
                let icon = beside(&found, known.id);
                return Some(ide(known, vec![found.display().to_string(), FOLDER.into()], found.display().to_string(), icon));
            }
        }
    }
    // The scripts of JetBrains Toolbox, then the PATH.
    let ext: &[&str] = if places.windows { &[".cmd", ".exe", ".bat", ""] } else { &[""] };
    let dirs = places.toolbox.iter().chain(places.path.iter());
    for dir in dirs {
        for command in known.commands {
            for e in ext {
                let candidate = dir.join(format!("{command}{e}"));
                if candidate.is_file() {
                    let icon = beside(&candidate, known.id);
                    return Some(ide(known, vec![candidate.display().to_string(), FOLDER.into()], candidate.display().to_string(), icon));
                }
            }
        }
    }
    None
}

/// Whether `program` can be run: a path that exists, or a name found in the `PATH`.
fn runnable(program: &str, path: &[PathBuf]) -> bool {
    let given = Path::new(program);
    if given.is_absolute() || given.components().count() > 1 {
        return given.is_file();
    }
    path.iter().any(|dir| dir.join(program).is_file())
}

/// The `.desktop` files of the applications, by name without the extension; the first of a name
/// wins, as for the system (the user's own folder first).
fn desktop_files(data_dirs: &[PathBuf]) -> Vec<(String, PathBuf)> {
    let mut seen = HashSet::new();
    let mut files = Vec::new();
    for dir in data_dirs {
        let Ok(entries) = std::fs::read_dir(dir.join("applications")) else { continue };
        let mut found: Vec<(String, PathBuf)> = entries
            .filter_map(Result::ok)
            .filter_map(|e| {
                let path = e.path();
                let stem = path.file_name()?.to_str()?.strip_suffix(".desktop")?.to_string();
                Some((stem, path))
            })
            .collect();
        found.sort();
        for (stem, path) in found {
            if seen.insert(stem.clone()) {
                files.push((stem, path));
            }
        }
    }
    files
}

/// What Ramure reads of a `.desktop` file: how it starts, and the icon it names.
struct Desktop {
    exec: String,
    icon: Option<String>,
}

/// The `Exec` and `Icon` lines of the `[Desktop Entry]` group of a `.desktop` file; none for one
/// that is hidden or is not an application.
fn read_desktop(file: &Path) -> Option<Desktop> {
    let text = std::fs::read_to_string(file).ok()?;
    let mut in_entry = false;
    let mut exec = None;
    let mut icon = None;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        if !in_entry {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        match key.trim() {
            "Exec" if exec.is_none() => exec = Some(value.trim().to_string()),
            "Icon" if icon.is_none() => icon = Some(value.trim().to_string()).filter(|v| !v.is_empty()),
            "Hidden" if value.trim() == "true" => return None,
            "Type" if value.trim() != "Application" => return None,
            _ => {}
        }
    }
    Some(Desktop { exec: exec?, icon })
}

/// The largest picture Ramure reads as an icon.
const ICON_MAX: u64 = 1024 * 1024;

/// A picture file as a `data:` URL: an SVG or a PNG, of a reasonable size.
fn picture(file: &Path) -> Option<String> {
    use base64::Engine;
    let mime = match file.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "svg" => "image/svg+xml",
        "png" => "image/png",
        _ => return None,
    };
    let meta = std::fs::metadata(file).ok()?;
    if !meta.is_file() || meta.len() > ICON_MAX {
        return None;
    }
    let bytes = std::fs::read(file).ok()?;
    Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// The icon a `.desktop` file names: a path, or a name looked for in the theme of icons
/// (`hicolor`, the largest first) and in `pixmaps`.
fn theme_icon(name: &str, data_dirs: &[PathBuf]) -> Option<String> {
    let given = Path::new(name);
    if given.is_absolute() {
        return picture(given);
    }
    const SIZES: &[&str] = &["scalable", "512x512", "256x256", "128x128", "96x96", "64x64", "48x48", "32x32"];
    for dir in data_dirs {
        for size in SIZES {
            for ext in ["svg", "png"] {
                if let Some(found) = picture(&dir.join("icons/hicolor").join(size).join("apps").join(format!("{name}.{ext}"))) {
                    return Some(found);
                }
            }
        }
        for ext in ["svg", "png"] {
            if let Some(found) = picture(&dir.join("pixmaps").join(format!("{name}.{ext}"))) {
                return Some(found);
            }
        }
    }
    None
}

/// The icon beside a program: `bin/webstorm.svg` beside `bin/webstorm.sh` or `webstorm64.exe`, as
/// JetBrains ships; the picture of VS Code and its kin in their `resources`.
fn beside(program: &Path, id: &str) -> Option<String> {
    let program = std::fs::canonicalize(program).unwrap_or_else(|_| program.to_path_buf());
    let dir = program.parent()?;
    let stem = program.file_stem()?.to_str()?;
    let stem = stem.strip_suffix("64").unwrap_or(stem);
    let mut candidates: Vec<PathBuf> = Vec::new();
    for name in [stem, id] {
        for ext in ["svg", "png"] {
            candidates.push(dir.join(format!("{name}.{ext}")));
        }
    }
    // VS Code, VSCodium, Cursor and Windsurf: Electron programs, their picture in `resources`.
    for base in [dir.to_path_buf(), dir.join("..")] {
        candidates.push(base.join("resources/app/resources/linux/code.png"));
        candidates.push(base.join("resources/app/resources/win32/code_150x150.png"));
    }
    candidates.iter().find_map(|c| picture(c))
}

/// The command of an `Exec` line: its arguments split as the specification of desktop entries
/// says, `%f`, `%F`, `%u` and `%U` becoming the folder, the other field codes dropped; the folder
/// last when no code names it.
fn desktop_command(exec: &str) -> Option<Vec<String>> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut started = false;
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            '\\' if quoted => {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            ' ' | '\t' if !quoted => {
                if started {
                    args.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            _ => {
                current.push(c);
                started = true;
            }
        }
    }
    if started {
        args.push(current);
    }
    let mut command = Vec::new();
    let mut folder = false;
    for arg in args {
        match arg.as_str() {
            "%f" | "%F" | "%u" | "%U" => {
                if !folder {
                    command.push(FOLDER.to_string());
                    folder = true;
                }
            }
            "%i" | "%c" | "%k" => {}
            _ => command.push(arg.replace("%%", "%")),
        }
    }
    if command.is_empty() || command[0] == FOLDER {
        return None;
    }
    if !folder {
        command.push(FOLDER.to_string());
    }
    Some(command)
}

/// A Windows place of the known list, if it exists: its first part is a variable, a `*` in a
/// part matches any folder there, the last by name winning.
fn windows_place(parts: &[&str], vars: &[(String, PathBuf)]) -> Option<PathBuf> {
    let (first, rest) = parts.split_first()?;
    let mut at = vars.iter().find(|(name, _)| name.eq_ignore_ascii_case(first))?.1.clone();
    for part in rest {
        if let Some((before, after)) = part.split_once('*') {
            let mut matches: Vec<PathBuf> = std::fs::read_dir(&at)
                .ok()?
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.is_dir() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(before) && n.ends_with(after)))
                .collect();
            matches.sort();
            at = matches.pop()?;
        } else {
            at = at.join(part);
        }
    }
    at.is_file().then_some(at)
}

/// A program chosen by hand ("Add another…"): keyed by its path, named by its file.
pub fn program(path: &str) -> Result<Ide, String> {
    let found = crate::system::find_program(path).ok_or_else(|| format!("No program named {} was found. Choose the program of your IDE.", path.trim()))?;
    let name = found.file_stem().and_then(|s| s.to_str()).unwrap_or("IDE").to_string();
    let shown = found.display().to_string();
    let icon = beside(&found, &name);
    Ok(Ide { id: shown.clone(), name: name.clone(), short: name, command: vec![shown.clone(), FOLDER.into()], path: shown, icon })
}

/// Opens `folder` in the IDE whose command is `command`. The IDE runs on its own; Ramure waits for
/// it on a thread, so that no finished process lingers.
pub fn open(command: &[String], folder: &str) -> Result<(), String> {
    let (program, args) = command.split_first().ok_or("This IDE has no command. Look again for the IDEs in the “Git” section of the settings.")?;
    let args: Vec<&str> = args.iter().map(|a| if a == FOLDER { folder } else { a.as_str() }).collect();
    let mut child = Command::new(program)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{program} could not be started: {e}. Look again for the IDEs in the “Git” section of the settings."))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[tauri::command]
pub async fn ide_list() -> Result<Vec<Ide>, String> {
    tauri::async_runtime::spawn_blocking(|| find_all(&Places::of_system())).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub fn ide_program(path: String) -> Result<Ide, String> {
    program(&path)
}

#[tauri::command]
pub fn ide_open(command: Vec<String>, folder: String) -> Result<(), String> {
    if !Path::new(&folder).is_dir() {
        return Err(format!("The folder “{folder}” no longer exists. Open the repository again from where it is now."));
    }
    open(&command, &folder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frozen;
    use std::fs;

    struct Scratch(PathBuf);
    impl Scratch {
        fn new(label: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!("ramure-ide-{label}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }
        /// `rel` is written with `/`; the path is made of its parts, so that on Windows it is the
        /// one the code finds, with `\`.
        fn file(&self, rel: &str, text: &str) -> PathBuf {
            let path = rel.split('/').fold(self.0.clone(), |path, part| path.join(part));
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn places(windows: bool) -> Places {
        Places { windows, data_dirs: vec![], toolbox: None, path: vec![], vars: vec![] }
    }

    #[test]
    fn exec_lines_are_split_as_the_specification_says() {
        assert_eq!(desktop_command("/usr/share/code/code --unity-launch %F").unwrap(), ["/usr/share/code/code", "--unity-launch", FOLDER]);
        assert_eq!(desktop_command("\"/opt/Web Storm/bin/webstorm.sh\" %u").unwrap(), ["/opt/Web Storm/bin/webstorm.sh", FOLDER]);
        assert_eq!(desktop_command("/usr/bin/flatpak run --branch=stable com.visualstudio.code --file-forwarding @@ %F @@").unwrap(), ["/usr/bin/flatpak", "run", "--branch=stable", "com.visualstudio.code", "--file-forwarding", "@@", FOLDER, "@@"]);
        // No code names the folder: it goes last. The other codes are dropped, %% is a %.
        assert_eq!(desktop_command("subl --class=x %i 100%%").unwrap(), ["subl", "--class=x", "100%", FOLDER]);
        assert_eq!(desktop_command("  "), None);
    }

    // `.desktop` files are Linux's: never read on Windows, where a path inside their quotes would
    // need its `\` escaped.
    #[cfg(unix)]
    #[test]
    fn a_desktop_file_gives_its_command_and_its_place() {
        let s = Scratch::new("desktop");
        let bin = s.file("opt/webstorm/bin/webstorm.sh", "#!/bin/sh\n");
        s.file("share/applications/jetbrains-webstorm-a1b2.desktop", &format!("[Desktop Entry]\nType=Application\nName=WebStorm 2025.2\nExec=\"{}\" %u\n[Desktop Action new]\nExec=other\n", bin.display()));
        // Hidden, or not an application: not offered.
        s.file("share/applications/code.desktop", "[Desktop Entry]\nType=Application\nExec=/nowhere/code %F\nHidden=true\n");
        let found = find_all(&Places { data_dirs: vec![s.0.join("share")], ..places(false) });
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "webstorm");
        assert_eq!(found[0].short, "WebStorm");
        assert_eq!(found[0].command, [bin.display().to_string(), FOLDER.to_string()]);
        assert_eq!(found[0].path, bin.display().to_string());
    }

    #[test]
    fn the_icon_of_an_ide_is_read_from_the_system() {
        let s = Scratch::new("icons");
        // Named by its .desktop file, found in the theme of icons.
        let code = s.file("bin/code", "#!/bin/sh\n");
        s.file("share/applications/code.desktop", &format!("[Desktop Entry]\nType=Application\nExec={} %F\nIcon=vscode\n", code.display()));
        s.file("share/icons/hicolor/256x256/apps/vscode.png", "png");
        // A path in the .desktop file.
        let zed = s.file("bin/zed", "#!/bin/sh\n");
        let zed_icon = s.file("opt/zed.svg", "<svg/>");
        s.file("share/applications/dev.zed.Zed.desktop", &format!("[Desktop Entry]\nType=Application\nExec={} %U\nIcon={}\n", zed.display(), zed_icon.display()));
        // No .desktop file: the picture beside the program, as JetBrains ships it, through the link
        // that the PATH holds.
        let launcher = s.file("opt/webstorm/bin/webstorm.sh", "#!/bin/sh\n");
        s.file("opt/webstorm/bin/webstorm.svg", "<svg/>");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&launcher, s.0.join("bin/webstorm")).unwrap();
        // Nothing to be found: no icon, Ramure's own stands for it.
        s.file("bin/subl", "#!/bin/sh\n");
        let found = find_all(&Places { data_dirs: vec![s.0.join("share")], path: vec![s.0.join("bin")], ..places(false) });
        let icon = |id: &str| found.iter().find(|i| i.id == id).and_then(|i| i.icon.clone());
        assert_eq!(icon("code").as_deref(), Some("data:image/png;base64,cG5n"));
        assert_eq!(icon("zed").as_deref(), Some("data:image/svg+xml;base64,PHN2Zy8+"));
        #[cfg(unix)]
        assert_eq!(icon("webstorm").as_deref(), Some("data:image/svg+xml;base64,PHN2Zy8+"));
        assert_eq!(icon("sublime"), None);
    }

    #[test]
    fn a_desktop_file_whose_program_is_gone_is_not_offered() {
        let s = Scratch::new("gone");
        s.file("share/applications/code.desktop", "[Desktop Entry]\nType=Application\nExec=/nowhere/at/all/code %F\n");
        assert!(find_all(&Places { data_dirs: vec![s.0.join("share")], ..places(false) }).is_empty());
    }

    #[test]
    fn toolbox_scripts_come_before_the_path_and_each_ide_comes_once() {
        let s = Scratch::new("path");
        let toolbox = s.file("toolbox/webstorm", "#!/bin/sh\n");
        s.file("bin/webstorm", "#!/bin/sh\n");
        let code = s.file("bin/code", "#!/bin/sh\n");
        let found = find_all(&Places { toolbox: Some(s.0.join("toolbox")), path: vec![s.0.join("bin")], ..places(false) });
        let ids: Vec<_> = found.iter().map(|i| i.id.as_str()).collect();
        // In the order of the known list.
        assert_eq!(ids, ["code", "webstorm"]);
        assert_eq!(found[1].path, toolbox.display().to_string());
        assert_eq!(found[0].command, [code.display().to_string(), FOLDER.to_string()]);
    }

    #[test]
    fn windows_places_take_the_newest_version() {
        let s = Scratch::new("windows");
        s.file("pf/JetBrains/WebStorm 2024.3/bin/webstorm64.exe", "");
        let newest = s.file("pf/JetBrains/WebStorm 2025.2/bin/webstorm64.exe", "");
        let code = s.file("local/Programs/Microsoft VS Code/Code.exe", "");
        let found = find_all(&Places { vars: vec![("ProgramFiles".into(), s.0.join("pf")), ("LOCALAPPDATA".into(), s.0.join("local"))], ..places(true) });
        let paths: Vec<_> = found.iter().map(|i| (i.id.as_str(), i.path.clone())).collect();
        assert_eq!(paths, [("code", code.display().to_string()), ("webstorm", newest.display().to_string())]);
    }

    #[test]
    fn the_folder_takes_its_place_among_the_arguments() {
        let s = Scratch::new("open");
        let out = s.0.join("args");
        let script = s.file("ide.sh", &format!("#!/bin/sh\nprintf '%s\\n' \"$@\" > '{}'\n", out.display()));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
            open(&[script.display().to_string(), "--new-window".into(), FOLDER.into(), "@@".into()], "/some folder").unwrap();
            for _ in 0..50 {
                if out.exists() && fs::read_to_string(&out).unwrap().lines().count() == 3 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert_eq!(fs::read_to_string(&out).unwrap(), "--new-window\n/some folder\n@@\n");
        }
        let _ = script;
        assert!(open(&[], "/tmp").is_err());
    }

    #[test]
    fn the_json_is_frozen() {
        let ide = Ide {
            id: "vscode".into(),
            name: "Visual Studio Code".into(),
            short: "VS Code".into(),
            command: vec!["/usr/bin/code".into(), "--new-window".into()],
            path: "/usr/bin/code".into(),
            icon: Some("data:image/png;base64,iVBORw0KGgo=".into()),
        };
        frozen::received("desktop", "Ide", &[ide.clone(), Ide { icon: None, ..ide }]);
    }
}
