//! The files that Ramure opens in another program (guidelines, 9.24).

/// How much of a file says whether it is text.
pub const START: u64 = 8192;

/// Whether a file reads as text, by its first `START` bytes: none of them is NUL. An empty file is
/// text.
pub fn is_text(start: &[u8]) -> bool {
    !start.contains(&0)
}

/// What tells a save of a file apart: its size, and its modified time in milliseconds.
pub fn stamp(size: u64, modified: u128) -> String {
    format!("{size}:{modified}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_told_by_its_first_bytes() {
        assert!(is_text(b"server {\n  listen 80;\n}\n"));
        assert!(is_text("é".as_bytes()));
        assert!(is_text(b""));
        assert!(!is_text(&[0x89, b'P', b'N', b'G', 0, 0, 0, 13]));
    }
}
