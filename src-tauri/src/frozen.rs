//! What the interface relies on, frozen while the code behind it moves: the commands it calls and
//! the events it receives, the JSON of every type that goes to it or comes from it, and the commands
//! that the command log shows for each git operation (`secondary/git_cli/frozen.rs`). All are compared with the
//! files of `src-tauri/frozen/`.
//!
//! A difference is a change of what the interface receives. When it is wanted,
//! `RAMURE_FREEZE=1 cargo test frozen` writes the files again, and their diff shows the change.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

/// The types of one context share a file, and each test writes its own.
static FILES: Mutex<()> = Mutex::new(());

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("frozen")
}

fn freezing() -> bool {
    std::env::var_os("RAMURE_FREEZE").is_some()
}

/// Says where two texts start to differ, and what to do about it.
fn difference(what: &str, frozen: &str, now: &str) -> String {
    let (mut old, mut new) = (frozen.lines(), now.lines());
    let mut line = 1;
    let (was, is) = loop {
        match (old.next(), new.next()) {
            (a, b) if a == b && a.is_some() => line += 1,
            (a, b) => break (a.unwrap_or("(nothing)"), b.unwrap_or("(nothing)")),
        }
    };
    format!(
        "{what} has changed, from its line {line}:\n  frozen: {was}\n  now:    {is}\n\
         If the change is wanted: RAMURE_FREEZE=1 cargo test frozen\n"
    )
}

/// Compares a text with the file of this name in `frozen/`.
pub fn text(name: &str, now: &str) {
    let path = folder().join(name);
    if freezing() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, now).unwrap();
        return;
    }
    let frozen = fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(frozen == now, "{}", difference(name, &frozen, now));
}

fn entry(context: &str, name: &str, now: Value) {
    let path = folder().join(format!("json/{context}.json"));
    let held = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let mut all: BTreeMap<String, Value> =
        fs::read_to_string(&path).map(|raw| serde_json::from_str(&raw).unwrap()).unwrap_or_default();
    if freezing() {
        all.insert(name.to_string(), now);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, serde_json::to_string_pretty(&all).unwrap() + "\n").unwrap();
        return;
    }
    drop(held);
    let frozen = all.remove(name).unwrap_or_default();
    let pretty = |value: &Value| serde_json::to_string_pretty(value).unwrap();
    assert!(frozen == now, "{}", difference(&format!("The JSON of {name} ({context})"), &pretty(&frozen), &pretty(&now)));
}

fn values<T: Serialize>(samples: &[T]) -> Vec<Value> {
    samples.iter().map(|sample| serde_json::to_value(sample).unwrap()).collect()
}

/// Freezes the JSON of a type that goes to the interface. The samples hold every variant of an
/// enum, and both states of a field that may be empty. When two types of the application have the
/// same name, what tells them apart follows in parentheses.
pub fn sent<T: Serialize>(context: &str, name: &str, samples: &[T]) {
    entry(context, name, json!({ "samples": values(samples) }));
}

/// Freezes the JSON of a type that comes from the interface, or from a file: it is read back too,
/// and the fields that may be left out are frozen with the value they then take.
pub fn received<T: Serialize + DeserializeOwned>(context: &str, name: &str, samples: &[T]) {
    let samples = values(samples);
    let read = |json: Value| serde_json::from_value::<T>(json).ok().map(|read| serde_json::to_value(read).unwrap());
    let mut optional = Map::new();
    for sample in &samples {
        assert_eq!(read(sample.clone()).as_ref(), Some(sample), "{name} is not read back as it is written");
        for key in sample.as_object().into_iter().flat_map(Map::keys) {
            let mut without = sample.clone();
            without.as_object_mut().unwrap().remove(key);
            if let Some(read) = read(without) {
                let value = read[key].clone();
                let before = optional.insert(key.clone(), value.clone());
                assert!(before.is_none_or(|before| before == value), "{name}: two values for a missing “{key}”");
            }
        }
    }
    entry(context, name, json!({ "samples": samples, "optional": optional }));
}

/// The sources of the application, this file aside.
fn sources(dir: &Path, found: &mut Vec<String>) {
    for path in fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().path()) {
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") && !path.ends_with("src/frozen.rs") {
            found.push(fs::read_to_string(&path).unwrap());
        }
    }
}

fn all_sources() -> Vec<String> {
    let mut found = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
    found
}

/// The identifier that follows one of these keywords at the start of a line, `pub` or not.
fn declared<'a>(line: &'a str, keywords: &[&str]) -> Option<&'a str> {
    let line = line.trim();
    let line = line.strip_prefix("pub").map_or(line, |rest| rest.trim_start_matches("(crate)").trim_start_matches("(super)").trim_start());
    let rest = keywords.iter().find_map(|k| line.strip_prefix(k))?;
    rest.split(|c: char| !c.is_alphanumeric() && c != '_').next()
}

/// A type without the modules that lead to it: they may move, and the interface sees none of them.
fn bare(kind: &str) -> String {
    let mut parts = kind.split("::");
    let mut all = parts.next().unwrap().to_string();
    for part in parts {
        all.truncate(all.trim_end_matches(|c: char| c.is_alphanumeric() || c == '_').len());
        all.push_str(part);
    }
    all
}

/// What the interface sees of a command: its name, the arguments it passes and what it gets back.
/// The state of the application and its handle are given by Tauri.
fn signature(source: &str) -> String {
    let source = source.split_whitespace().collect::<Vec<_>>().join(" ");
    let (_, item) = source.split_once("fn ").unwrap();
    let open = item.find('(').unwrap();
    let name = item[..open].split('<').next().unwrap();
    let (mut depth, mut start, mut arguments) = (0, open + 1, Vec::new());
    let mut end = open;
    for (at, c) in item.char_indices().skip_while(|(at, _)| *at < open) {
        match c {
            '(' | '<' | '[' => depth += 1,
            ')' | '>' | ']' => depth -= 1,
            _ => {}
        }
        if (c == ',' && depth == 1) || depth == 0 {
            arguments.push(item[start..at].trim());
            start = at + 1;
        }
        if depth == 0 {
            end = at + 1;
            break;
        }
    }
    let result = item[end..].split('{').next().unwrap().trim();
    let given = ["State<", "AppHandle"];
    let arguments: Vec<String> = arguments
        .iter()
        .filter_map(|argument| argument.split_once(": "))
        .map(|(name, kind)| (name.trim_start_matches("mut "), bare(kind)))
        .filter(|(_, kind)| !given.iter().any(|g| kind.starts_with(g)))
        .map(|(name, kind)| format!("{name}: {kind}"))
        .collect();
    format!("{name}({}) {}", arguments.join(", "), bare(result)).trim_end().to_string()
}

#[test]
fn a_signature_keeps_what_the_interface_sees() {
    let source = "\npub async fn save<R: Runtime>(\n    app: tauri::AppHandle<R>,\n    state: State<'_, Store>,\n    host: store::Host,\n    all: HashMap<String, Vec<u8>>,\n) -> Result<Vec<store::Host>, String> {\n    x(a, b)\n}";
    assert_eq!(signature(source), "save(host: Host, all: HashMap<String, Vec<u8>>) -> Result<Vec<Host>, String>");
    assert_eq!(signature("pub fn stop() { f(1) }"), "stop()");
}

/// The commands and the events are called by their name: a new name compiles, and fails only when
/// the interface calls the old one.
#[test]
fn the_commands_and_the_events_are_frozen() {
    let (mut commands, mut events, mut registered) = (Vec::new(), Vec::new(), Vec::new());
    for source in all_sources() {
        commands.extend(source.split("#[tauri::command]").skip(1).map(signature));
        events.extend(source.split(".emit(\"").skip(1).map(|rest| rest.split('"').next().unwrap().to_string()));
        if let Some((_, list)) = source.split_once("generate_handler![") {
            let list = list.split(']').next().unwrap().split(',').map(str::trim).filter(|path| !path.is_empty());
            registered.extend(list.map(|path| path.rsplit("::").next().unwrap().to_string()));
        }
    }
    commands.sort();
    events.sort();
    registered.sort();
    let names: Vec<&str> = commands.iter().map(|command| command.split('(').next().unwrap()).collect();
    assert_eq!(names, registered, "the commands of the sources, then those given to Tauri");
    text("interface.txt", &format!("Commands\n{}\n\nEvents\n{}\n", commands.join("\n"), events.join("\n")));
}

/// A new type that crosses to the interface joins the others.
#[test]
fn every_type_in_json_is_frozen() {
    if freezing() {
        return;
    }
    let mut types = Vec::new();
    for source in all_sources() {
        for part in source.split("#[derive(").skip(1) {
            let (traits, rest) = part.split_once(")]").unwrap();
            if traits.contains("Serialize") || traits.contains("Deserialize") {
                types.push(rest.lines().find_map(|line| declared(line, &["struct ", "enum "])).unwrap().to_string());
            }
        }
    }
    let mut gone = Vec::new();
    for file in fs::read_dir(folder().join("json")).unwrap() {
        let all: Map<String, Value> = serde_json::from_str(&fs::read_to_string(file.unwrap().path()).unwrap()).unwrap();
        for name in all.keys() {
            match types.iter().position(|found| Some(found.as_str()) == name.split(" (").next()) {
                Some(at) => drop(types.remove(at)),
                None => gone.push(name.clone()),
            }
        }
    }
    assert!(types.is_empty(), "in the sources, but not in src-tauri/frozen/json: {types:?}");
    assert!(gone.is_empty(), "in src-tauri/frozen/json, but not in the sources: {gone:?}");
}

/// A new git command that logs what it runs joins the others.
#[test]
fn every_git_command_is_frozen() {
    if freezing() {
        return;
    }
    // They return no command log.
    let silent = ["git_clone_cancel", "git_last_fetch"];
    let mut logs = String::new();
    for file in fs::read_dir(folder().join("git")).unwrap() {
        logs.push_str(&fs::read_to_string(file.unwrap().path()).unwrap());
    }
    let mut commands = 0;
    for source in all_sources() {
        for part in source.split("#[tauri::command]").skip(1) {
            let Some(name) = part.lines().find_map(|line| declared(line, &["async fn ", "fn "])) else { continue };
            if name.starts_with("git_") && !silent.contains(&name) {
                commands += 1;
                assert!(logs.lines().any(|line| line.starts_with(&format!("{name}: "))), "{name} is in no file of src-tauri/frozen/git");
            }
        }
    }
    assert!(commands > 30, "{commands} git commands found in the sources");
}
