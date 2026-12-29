use std::sync::Arc;

use crate::desktop::ports::primary::ReadClipboard;
use crate::desktop::ports::secondary::Clipboard;

pub struct Pasting {
    pub clipboard: Arc<dyn Clipboard>,
}

impl ReadClipboard for Pasting {
    fn text(&self) -> Result<String, String> {
        self.clipboard.text()?.ok_or_else(|| "The clipboard holds no text.".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clipboard_without_text_is_said() {
        struct Holds(Result<Option<String>, String>);
        impl Clipboard for Holds {
            fn text(&self) -> Result<Option<String>, String> {
                self.0.clone()
            }
        }
        let paste = |holds| Pasting { clipboard: Arc::new(Holds(holds)) }.text();
        assert_eq!(paste(Ok(Some("a\nb".into()))), Ok("a\nb".into()));
        assert_eq!(paste(Ok(Some(String::new()))), Ok(String::new()));
        assert_eq!(paste(Ok(None)), Err("The clipboard holds no text.".into()));
        assert_eq!(paste(Err("The clipboard could not be read (busy).".into())), Err("The clipboard could not be read (busy).".into()));
    }
}
