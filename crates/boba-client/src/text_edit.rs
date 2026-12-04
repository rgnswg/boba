//! Caret + selection editing for single-line menu input fields.
//!
//! Fields only accept printable ASCII (or digits), so byte index == char index
//! and caret/anchor are plain byte offsets into the buffer.

/// Whether `ch` is accepted by a field with the given filter.
#[inline]
pub fn is_allowed(ch: char, digits_only: bool) -> bool {
    if digits_only {
        ch.is_ascii_digit()
    } else {
        (' '..='~').contains(&ch)
    }
}

/// Caret position one word to the left (skips spaces, then the word).
pub fn word_left(buf: &str, caret: usize) -> usize {
    let b = buf.as_bytes();
    let mut i = caret.min(b.len());
    while i > 0 && b[i - 1] == b' ' {
        i -= 1;
    }
    while i > 0 && b[i - 1] != b' ' {
        i -= 1;
    }
    i
}

/// Caret position one word to the right (skips the word, then spaces).
pub fn word_right(buf: &str, caret: usize) -> usize {
    let b = buf.as_bytes();
    let mut i = caret.min(b.len());
    while i < b.len() && b[i] != b' ' {
        i += 1;
    }
    while i < b.len() && b[i] == b' ' {
        i += 1;
    }
    i
}

/// Caret plus selection anchor. The selection is the range between `anchor`
/// and `caret`; it is empty when they are equal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TextCursor {
    pub caret: usize,
    pub anchor: usize,
}

impl TextCursor {
    pub fn at(pos: usize) -> Self {
        Self { caret: pos, anchor: pos }
    }

    /// Clamps both ends into `buf` (it may have been replaced externally).
    pub fn clamp(&mut self, buf: &str) {
        self.caret = self.caret.min(buf.len());
        self.anchor = self.anchor.min(buf.len());
    }

    /// Selected byte range `(start, end)`, or `None` when nothing is selected.
    pub fn selection(&self) -> Option<(usize, usize)> {
        (self.caret != self.anchor).then(|| (self.caret.min(self.anchor), self.caret.max(self.anchor)))
    }

    /// Moves the caret to `pos`; with `extend` the anchor stays put (selecting).
    pub fn move_to(&mut self, pos: usize, extend: bool) {
        self.caret = pos;
        if !extend {
            self.anchor = pos;
        }
    }

    pub fn select_all(&mut self, buf: &str) {
        self.anchor = 0;
        self.caret = buf.len();
    }

    /// Left arrow: collapses a selection to its start, else steps/word-jumps left.
    pub fn left(&mut self, buf: &str, word: bool, extend: bool) {
        match self.selection() {
            Some((start, _)) if !extend => self.move_to(start, false),
            _ => {
                let pos = if word { word_left(buf, self.caret) } else { self.caret.saturating_sub(1) };
                self.move_to(pos, extend);
            }
        }
    }

    /// Right arrow: collapses a selection to its end, else steps/word-jumps right.
    pub fn right(&mut self, buf: &str, word: bool, extend: bool) {
        match self.selection() {
            Some((_, end)) if !extend => self.move_to(end, false),
            _ => {
                let pos = if word { word_right(buf, self.caret) } else { (self.caret + 1).min(buf.len()) };
                self.move_to(pos, extend);
            }
        }
    }

    /// Removes the selected text. Returns whether anything was selected.
    pub fn delete_selection(&mut self, buf: &mut String) -> bool {
        let Some((start, end)) = self.selection() else { return false };
        buf.replace_range(start..end, "");
        *self = Self::at(start);
        true
    }

    /// Replaces the selection with every allowed char of `text`, stopping once
    /// `buf` reaches `max_len`. Disallowed chars (newlines, tabs, non-ASCII) are skipped.
    pub fn insert(&mut self, buf: &mut String, text: &str, max_len: usize, digits_only: bool) {
        self.clamp(buf);
        self.delete_selection(buf);
        for ch in text.chars() {
            if buf.len() >= max_len {
                break;
            }
            if is_allowed(ch, digits_only) {
                buf.insert(self.caret, ch);
                self.caret += 1;
            }
        }
        self.anchor = self.caret;
    }

    /// Backspace: deletes the selection, else the char before the caret
    /// (or everything before it with `to_start`).
    pub fn backspace(&mut self, buf: &mut String, to_start: bool) {
        self.clamp(buf);
        if self.delete_selection(buf) || self.caret == 0 {
            return;
        }
        let start = if to_start { 0 } else { self.caret - 1 };
        buf.replace_range(start..self.caret, "");
        *self = Self::at(start);
    }

    /// Delete: deletes the selection, else the char after the caret.
    pub fn delete(&mut self, buf: &mut String) {
        self.clamp(buf);
        if !self.delete_selection(buf) && self.caret < buf.len() {
            buf.remove(self.caret);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cur(caret: usize, anchor: usize) -> TextCursor {
        TextCursor { caret, anchor }
    }

    #[test]
    fn insert_at_caret_in_middle() {
        let mut s = String::from("helo");
        let mut c = TextCursor::at(3);
        c.insert(&mut s, "l", 18, false);
        assert_eq!((s.as_str(), c), ("hello", TextCursor::at(4)));
    }

    #[test]
    fn paste_filters_and_respects_max_len() {
        let mut s = String::new();
        let mut c = TextCursor::at(0);
        c.insert(&mut s, "127.0.0.1:7777\n", 28, false);
        assert_eq!(s, "127.0.0.1:7777");
        assert_eq!(c, TextCursor::at(s.len()));

        let mut p = String::from("7");
        let mut c = TextCursor::at(1);
        c.insert(&mut p, "a7b78-99999", 5, true);
        assert_eq!((p.as_str(), c), ("77789", TextCursor::at(5)));
    }

    #[test]
    fn paste_replaces_selection_even_when_field_is_full() {
        let mut s = String::from("127.0.0.1:7777127.0.0.1:7777");
        let mut c = TextCursor::at(s.len());
        c.insert(&mut s, "x", 28, false);
        assert_eq!(s.len(), 28, "full field rejects extra input");
        c.select_all(&s);
        c.insert(&mut s, "10.0.0.5:7777", 28, false);
        assert_eq!((s.as_str(), c), ("10.0.0.5:7777", TextCursor::at(13)));
    }

    #[test]
    fn backspace_and_delete_around_caret() {
        let mut s = String::from("abcd");
        let mut c = TextCursor::at(2);
        c.backspace(&mut s, false);
        assert_eq!((s.as_str(), c), ("acd", TextCursor::at(1)));
        c.delete(&mut s);
        assert_eq!((s.as_str(), c), ("ad", TextCursor::at(1)));
        let mut c0 = TextCursor::at(0);
        c0.backspace(&mut s, false);
        assert_eq!(s, "ad");
        let mut end = TextCursor::at(2);
        end.delete(&mut s);
        assert_eq!(s, "ad");
    }

    #[test]
    fn backspace_and_delete_remove_selection() {
        let mut s = String::from("hello world");
        let mut c = cur(2, 8);
        c.backspace(&mut s, false);
        assert_eq!((s.as_str(), c), ("herld", TextCursor::at(2)));
        let mut c = cur(4, 1);
        c.delete(&mut s);
        assert_eq!((s.as_str(), c), ("hd", TextCursor::at(1)));
    }

    #[test]
    fn backspace_to_start_keeps_tail() {
        let mut s = String::from("hello world");
        let mut c = TextCursor::at(6);
        c.backspace(&mut s, true);
        assert_eq!((s.as_str(), c), ("world", TextCursor::at(0)));
    }

    #[test]
    fn stale_cursor_is_clamped() {
        let mut s = String::from("ab");
        let mut c = cur(99, 50);
        c.backspace(&mut s, false);
        assert_eq!((s.as_str(), c), ("a", TextCursor::at(1)));
    }

    #[test]
    fn shift_arrows_extend_and_plain_arrows_collapse() {
        let s = "abcdef";
        let mut c = TextCursor::at(2);
        c.right(s, false, true);
        c.right(s, false, true);
        assert_eq!(c.selection(), Some((2, 4)));
        c.left(s, false, false);
        assert_eq!(c, TextCursor::at(2));
        c.select_all(s);
        c.right(s, false, false);
        assert_eq!(c, TextCursor::at(6));
    }

    #[test]
    fn word_jumps() {
        let s = "foo  bar baz";
        assert_eq!(word_left(s, s.len()), 9);
        assert_eq!(word_left(s, 9), 5);
        assert_eq!(word_left(s, 5), 0);
        assert_eq!(word_right(s, 0), 5);
        assert_eq!(word_right(s, 5), 9);
        assert_eq!(word_right(s, 9), s.len());
    }
}
