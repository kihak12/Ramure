//! What a terminal session showed, as readable text.
//!
//! The text is rendered line by line, as a terminal would without moving the cursor: control
//! sequences are removed, a carriage return rewrites the line (a progress bar keeps its final
//! state), a backspace moves back. A full-screen program (vim, htop, less) leaves only one line:
//! its display does not read as text.

/// The line that replaces the display of a full-screen program.
const FULL_SCREEN: &str = "[full-screen display omitted]";

/// Where the parsing of an escape sequence stands.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Escape {
    None,
    /// After ESC.
    Start,
    /// In `ESC [ … final`.
    Csi,
    /// In `ESC ] …` or `ESC P …`, up to BEL or `ESC \`.
    Text,
    /// An ESC in a text sequence: perhaps its end.
    TextEsc,
    /// `ESC (` and the like: one more byte, then the end.
    Charset,
}

/// The rendered text of a terminal stream.
#[derive(Debug)]
pub struct Render {
    line: Vec<char>,
    col: usize,
    escape: Escape,
    params: String,
    /// Bytes of a UTF-8 character split between two packets.
    pending: Vec<u8>,
    /// A full-screen program holds the screen: nothing is written.
    alternate: bool,
}

impl Default for Render {
    fn default() -> Self {
        Render { line: Vec::new(), col: 0, escape: Escape::None, params: String::new(), pending: Vec::new(), alternate: false }
    }
}

impl Render {
    /// Renders `bytes`; returns the finished lines, without their line ending.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<String> {
        let mut data = std::mem::take(&mut self.pending);
        data.extend_from_slice(bytes);
        let text = match std::str::from_utf8(&data) {
            Ok(text) => text.to_string(),
            Err(e) if e.error_len().is_none() => {
                // The end of the packet splits a character: it waits for the next packet.
                let valid = e.valid_up_to();
                self.pending = data[valid..].to_vec();
                String::from_utf8_lossy(&data[..valid]).into_owned()
            }
            Err(_) => String::from_utf8_lossy(&data).into_owned(),
        };
        let mut out = Vec::new();
        for c in text.chars() {
            self.char(c, &mut out);
        }
        out
    }

    /// Continues a line that is already on the screen, such as a prompt.
    pub fn resume(&mut self, line: &str) {
        self.line = line.chars().collect();
        self.col = self.line.len();
    }

    /// The line that is not finished, such as a prompt; none under a full-screen program.
    pub fn unfinished(&self) -> Option<String> {
        if self.line.is_empty() || self.alternate {
            return None;
        }
        Some(self.line.iter().collect::<String>().trim_end().to_string())
    }

    fn char(&mut self, c: char, out: &mut Vec<String>) {
        match self.escape {
            Escape::Start => {
                self.escape = match c {
                    '[' => {
                        self.params.clear();
                        Escape::Csi
                    }
                    ']' | 'P' | '_' | '^' | 'X' => Escape::Text,
                    '(' | ')' | '*' | '+' | '#' | '%' => Escape::Charset,
                    _ => Escape::None,
                };
                return;
            }
            Escape::Csi => {
                if ('\u{40}'..='\u{7e}').contains(&c) {
                    self.escape = Escape::None;
                    self.csi(c, out);
                } else {
                    self.params.push(c);
                }
                return;
            }
            Escape::Text => {
                match c {
                    '\u{7}' => self.escape = Escape::None,
                    '\u{1b}' => self.escape = Escape::TextEsc,
                    _ => {}
                }
                return;
            }
            Escape::TextEsc => {
                self.escape = if c == '\\' { Escape::None } else { Escape::Text };
                return;
            }
            Escape::Charset => {
                self.escape = Escape::None;
                return;
            }
            Escape::None => {}
        }
        match c {
            '\u{1b}' => self.escape = Escape::Start,
            _ if self.alternate => {}
            '\n' => self.end_line(out),
            '\r' => self.col = 0,
            '\u{8}' => self.col = self.col.saturating_sub(1),
            '\t' => {
                let next = (self.col / 8 + 1) * 8;
                while self.col < next {
                    self.put(' ');
                }
            }
            _ if c.is_control() => {}
            _ => self.put(c),
        }
    }

    fn put(&mut self, c: char) {
        if self.col < self.line.len() {
            self.line[self.col] = c;
        } else {
            self.line.resize(self.col, ' ');
            self.line.push(c);
        }
        self.col += 1;
    }

    fn end_line(&mut self, out: &mut Vec<String>) {
        let text: String = self.line.iter().collect();
        out.push(text.trim_end().to_string());
        self.line.clear();
        self.col = 0;
    }

    fn csi(&mut self, last: char, out: &mut Vec<String>) {
        let private = self.params.starts_with('?');
        let numbers: Vec<usize> =
            self.params.trim_start_matches('?').split(';').map(|n| n.parse().unwrap_or(0)).collect();
        let n = numbers.first().copied().unwrap_or(0).max(1);
        match (private, last) {
            // Alternate screen: a full-screen program takes over, then gives it back.
            (true, 'h') if numbers.iter().any(|&m| matches!(m, 47 | 1047 | 1049)) => {
                if !self.alternate {
                    if !self.line.is_empty() {
                        self.end_line(out);
                    }
                    out.push(FULL_SCREEN.to_string());
                    self.alternate = true;
                }
            }
            (true, 'l') if numbers.iter().any(|&m| matches!(m, 47 | 1047 | 1049)) => {
                self.alternate = false;
                self.line.clear();
                self.col = 0;
            }
            _ if self.alternate => {}
            // Erase the end of the line (0), its start (1), or the whole line (2).
            (false, 'K') => match numbers.first().copied().unwrap_or(0) {
                0 => self.line.truncate(self.col),
                1 => (0..self.col.min(self.line.len())).for_each(|i| self.line[i] = ' '),
                _ => self.line.clear(),
            },
            (false, 'C') => self.col += n,
            (false, 'D') => self.col = self.col.saturating_sub(n),
            (false, 'G') => self.col = n - 1,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(chunks: &[&[u8]]) -> Vec<String> {
        let mut r = Render::default();
        chunks.iter().flat_map(|c| r.feed(c)).collect()
    }

    #[test]
    fn removes_colors_and_titles() {
        let lines = render(&[b"\x1b]0;root@vm: ~\x07\x1b[01;32mroot@vm\x1b[00m:~# ls\r\n\x1b[0m\x1b[01;34mfolder\x1b[0m  file\r\n"]);
        assert_eq!(lines, vec!["root@vm:~# ls", "folder  file"]);
    }

    #[test]
    fn a_progress_bar_keeps_its_final_state() {
        let lines = render(&[b"Progress: 10%\rProgress: 50%\rProgress: 100%\r\n", b"done\n"]);
        assert_eq!(lines, vec!["Progress: 100%", "done"]);
        // A shorter line that erases the end of it.
        let lines = render(&[b"abcdef\r\x1b[Kxy\r\n"]);
        assert_eq!(lines, vec!["xy"]);
    }

    #[test]
    fn backspace_and_tab() {
        assert_eq!(render(&[b"wordx\x08 \x08s\r\n"]), vec!["words"]);
        assert_eq!(render(&[b"a\tb\r\n"]), vec!["a       b"]);
    }

    #[test]
    fn a_full_screen_program_leaves_only_one_line() {
        let lines = render(&[b"$ vim notes\r\n\x1b[?1049h\x1b[H\x1b[2Jvim content\r\n~\r\n", b"\x1b[?1049l$ next\r\n"]);
        assert_eq!(lines, vec!["$ vim notes", FULL_SCREEN, "$ next"]);
    }

    #[test]
    fn a_character_split_between_two_packets() {
        let text = "✓ done\n".as_bytes();
        let (a, b) = text.split_at(2); // splits the "✓"
        assert_eq!(render(&[a, b]), vec!["✓ done"]);
    }

    #[test]
    fn a_line_that_is_not_finished_is_continued_or_given_back() {
        let mut r = Render::default();
        assert_eq!(r.unfinished(), None);
        r.resume("$ ec");
        assert_eq!(r.feed(b"ho ok\r\n"), vec!["$ echo ok"]);
        r.feed(b"$ ");
        assert_eq!(r.unfinished().as_deref(), Some("$"));
        // The display of a full-screen program is not a line.
        r.feed(b"\x1b[?1049hvim");
        assert_eq!(r.unfinished(), None);
    }
}
