//! The clipboard of the system: WebKitGTK does not let a page read it.

use arboard::Error;
use ramure_domain::desktop::ports::secondary::Clipboard;

use super::System;

impl Clipboard for System {
    fn text(&self) -> Result<Option<String>, String> {
        let mut clipboard = arboard::Clipboard::new().map_err(|e| format!("The clipboard could not be opened ({e})."))?;
        text_of(clipboard.get_text())
    }
}

fn text_of(answer: Result<String, Error>) -> Result<Option<String>, String> {
    match answer {
        Ok(text) => Ok(Some(text)),
        // An image, or nothing: there is no text to paste. X11 says so of an image with an error of
        // its own.
        Err(Error::ContentNotAvailable | Error::ConversionFailure) => Ok(None),
        Err(Error::Unknown { description }) if description.contains("incorrect type") => Ok(None),
        Err(other) => Err(format!("The clipboard could not be read ({other}).")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_image_is_no_text_and_no_failure() {
        assert_eq!(text_of(Ok("a".into())), Ok(Some("a".into())));
        for image in [Error::ContentNotAvailable, Error::ConversionFailure, Error::Unknown { description: "incorrect type received from clipboard".into() }] {
            assert_eq!(text_of(Err(image)), Ok(None));
        }
        for other in [Error::ClipboardOccupied, Error::Unknown { description: "no answer".into() }] {
            assert!(text_of(Err(other)).unwrap_err().starts_with("The clipboard could not be read ("));
        }
    }
}
