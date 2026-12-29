//! What a terminal is, on a server or on this machine.

/// Its size, in characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Size {
    pub cols: u32,
    pub rows: u32,
}

impl Size {
    /// Two columns and two rows at least: a panel that is folded has room for none, and programs do
    /// not expect that.
    pub fn new(cols: u32, rows: u32) -> Self {
        Size { cols: cols.max(2), rows: rows.max(2) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terminal_always_has_room_for_something() {
        assert_eq!(Size::new(80, 24), Size { cols: 80, rows: 24 });
        assert_eq!(Size::new(0, 1), Size { cols: 2, rows: 2 });
    }
}
