//! Files dropped onto the window from the system: Explorer, the Files of Ubuntu, any other
//! program. Their paths, which a pane copies as it copies the rows of another pane (guidelines,
//! 9.24).
//!
//! The window keeps the drag and drop of the page (`dragDropEnabled` is off in tauri.conf.json):
//! dragging rows between panes needs it, and Tauri's own handler of dropped files would take it
//! away on Windows. The page sees a drag from outside, but a webview hides the paths of its files.
//! They are read beside it:
//!
//! - On Linux, WebKitGTK asks a drag for its list of URIs as the pointer enters the window, before
//!   the page hears of it; the signal `drag-data-received` of the view gives that list. Its paths
//!   are kept, sent to the page as the event `files-dragged`, and taken at the drop with
//!   `files_dragged`.
//! - On Windows, the page hands the files of its `drop` event to WebView2, with
//!   `chrome.webview.postMessageWithAdditionalObjects`: WebView2 gives their paths to this side,
//!   which sends them to the page as the event `files-dropped`.
//!
//! Where the page takes nothing, WebKitGTK would open what is dropped in place of the page: the
//! webview opens only the pages of the application.

use std::sync::Mutex;

use tauri::plugin::TauriPlugin;
use tauri::{Runtime, State, Url, WebviewWindow};

/// What the page posts with the files of a drop, on Windows. Kept in step with `files/drop.ts`.
#[cfg_attr(not(windows), allow(dead_code))]
const DROPPED: &str = "ramure:dropped-files";

/// The paths of the drag from outside that last entered the window, on Linux.
#[derive(Default)]
pub struct Dragged(Mutex<Vec<String>>);

/// The paths of the files dropped from outside, taken: a drop never reads those of an earlier drag.
/// On Windows they come with the event `files-dropped` instead, and this is empty.
#[tauri::command]
pub fn files_dragged(state: State<'_, Dragged>) -> Vec<String> {
    std::mem::take(&mut *state.0.lock().unwrap())
}

/// A dropped file or link never replaces the page (guidelines, 9.24): the webview opens only the
/// pages of the application.
pub fn guard<R: Runtime>() -> TauriPlugin<R> {
    tauri::plugin::Builder::new("drop-guard").on_navigation(|_, url| own(url)).build()
}

/// A page of the application: `tauri://localhost` on Linux, `http://tauri.localhost` on Windows,
/// the server of `npm run tauri dev` in a debug build. Never a file, never another site.
fn own(url: &Url) -> bool {
    match url.scheme() {
        "file" => false,
        "http" | "https" => {
            let host = url.host_str();
            host == Some("tauri.localhost") || (cfg!(debug_assertions) && matches!(host, Some("localhost" | "127.0.0.1")))
        }
        _ => true,
    }
}

/// Starts listening to the drags from outside of the window.
#[cfg(target_os = "linux")]
pub fn listen(window: &WebviewWindow) {
    use gtk::prelude::*;
    use tauri::{Emitter, Manager};

    let app = window.app_handle().clone();
    let _ = window.with_webview(move |webview| {
        webview.inner().connect_drag_data_received(move |_, _, _, _, data, _, _| {
            // The list of URIs of the drag, and only it: WebKit asks for the other forms too.
            if data.target().name() != "text/uri-list" {
                return;
            }
            // A link dragged from a browser is a URI too, but no file of this machine.
            let paths: Vec<String> = data
                .uris()
                .iter()
                .filter_map(|uri| gtk::glib::filename_from_uri(uri).ok())
                .filter_map(|(path, _)| path.to_str().map(str::to_string))
                .collect();
            *app.state::<Dragged>().0.lock().unwrap() = paths.clone();
            let _ = app.emit("files-dragged", paths);
        });
    });
}

/// Starts listening to the files the page hands over at a drop.
#[cfg(windows)]
pub fn listen(window: &WebviewWindow) {
    use tauri::{Emitter, Manager};
    use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2File, ICoreWebView2WebMessageReceivedEventArgs2};
    use webview2_com::{take_pwstr, WebMessageReceivedEventHandler};
    use windows_core::{Interface, PWSTR};

    let app = window.app_handle().clone();
    let _ = window.with_webview(move |webview| {
        let handler = WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut message = PWSTR::null();
            // Not a string: not this message.
            if unsafe { args.TryGetWebMessageAsString(&mut message) }.is_err() {
                return Ok(());
            }
            if take_pwstr(message) != DROPPED {
                return Ok(());
            }
            let mut paths = Vec::new();
            // A WebView2 runtime older than 1.0.1518 has no files beside a message: no paths, and
            // the page says the drop could not be read.
            if let Ok(args) = args.cast::<ICoreWebView2WebMessageReceivedEventArgs2>()
                && let Ok(objects) = unsafe { args.AdditionalObjects() }
            {
                let mut count = 0;
                let _ = unsafe { objects.Count(&mut count) };
                for i in 0..count {
                    let Ok(file) = unsafe { objects.GetValueAtIndex(i) }.and_then(|o| o.cast::<ICoreWebView2File>()) else {
                        continue;
                    };
                    let mut path = PWSTR::null();
                    if unsafe { file.Path(&mut path) }.is_ok() {
                        paths.push(take_pwstr(path));
                    }
                }
            }
            let _ = app.emit("files-dropped", paths);
            Ok(())
        }));
        let mut token = 0;
        // The channel of Tauri's own messages hears this one too, and logs that it is none of its
        // own: harmless.
        if let Ok(core) = unsafe { webview.controller().CoreWebView2() } {
            let _ = unsafe { core.add_WebMessageReceived(&handler, &mut token) };
        }
    });
}

/// Elsewhere (macOS is not a target), a drop from outside brings no paths.
#[cfg(not(any(target_os = "linux", windows)))]
pub fn listen(_window: &WebviewWindow) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_webview_opens_only_the_pages_of_the_application() {
        let own = |url: &str| own(&Url::parse(url).unwrap());
        assert!(own("tauri://localhost/"));
        assert!(own("http://tauri.localhost/index.html"));
        assert!(own("https://tauri.localhost/"));
        // The server of `npm run tauri dev`, in a debug build only.
        assert_eq!(own("http://localhost:1420/"), cfg!(debug_assertions));
        assert!(own("about:blank"));
        assert!(!own("file:///home/alice/report.pdf"));
        assert!(!own("file:///C:/Users/alice/report.pdf"));
        assert!(!own("https://example.com/report.pdf"));
        assert!(!own("http://tauri.localhost.example.com/"));
    }
}
