// Keeps a console from opening on Windows in the release build. Do not remove.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // git runs Ramure again during an interactive rebase: no window then.
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = ramure_lib::sequence_editor(&args) {
        std::process::exit(code);
    }
    ramure_lib::run();
}
