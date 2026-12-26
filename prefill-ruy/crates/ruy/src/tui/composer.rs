use crate::tui::app::AppState;

/// UTF-8 safe cursor, editing, history, and multi-line navigation helpers for the TUI composer.
impl AppState {
    pub(crate) fn set_input(&mut self, text: String) {
        self.cursor = text.len();
        self.input = text;
        self.history_idx = None;
        self.cmd_selected = 0;
    }

    pub(crate) fn clear_input(&mut self) {
        self.input.clear();
        self.cursor = 0;
        self.history_idx = None;
        self.cmd_selected = 0;
    }

    pub(crate) fn insert_char(&mut self, ch: char) {
        self.input.insert(self.cursor, ch);
        self.cursor += ch.len_utf8();
        self.history_idx = None;
        self.cmd_selected = 0;
    }

    pub(crate) fn delete_char_before(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let prev = prev_char_boundary(&self.input, self.cursor);
        self.input.drain(prev..self.cursor);
        self.cursor = prev;
        self.history_idx = None;
        self.cmd_selected = 0;
    }

    pub(crate) fn delete_char_at(&mut self) {
        if self.cursor >= self.input.len() {
            return;
        }
        let next = next_char_boundary(&self.input, self.cursor);
        self.input.drain(self.cursor..next);
        self.history_idx = None;
    }

    pub(crate) fn cycle_history(&mut self, up: bool) {
        if up {
            if self.history.is_empty() {
                return;
            }
            let next = self
                .history_idx
                .map_or(self.history.len() - 1, |i| i.saturating_sub(1));
            self.history_idx = Some(next);
            self.input = self.history[next].clone();
            self.cursor = self.input.len();
        } else if let Some(idx) = self.history_idx {
            if idx + 1 < self.history.len() {
                self.history_idx = Some(idx + 1);
                self.input = self.history[idx + 1].clone();
                self.cursor = self.input.len();
            } else {
                self.clear_input();
            }
        }
    }
}

pub(crate) fn prev_char_boundary(s: &str, idx: usize) -> usize {
    s[..idx.min(s.len())]
        .char_indices()
        .next_back()
        .map_or(0, |(i, _)| i)
}

pub(crate) fn next_char_boundary(s: &str, idx: usize) -> usize {
    let clamped = idx.min(s.len());
    s[clamped..]
        .chars()
        .next()
        .map_or(s.len(), |ch| clamped + ch.len_utf8())
}

pub(crate) fn prev_word_boundary(s: &str, idx: usize) -> usize {
    let mut pos = idx.min(s.len());
    while pos > 0 {
        let prev = prev_char_boundary(s, pos);
        if !s[prev..pos].chars().all(char::is_whitespace) {
            break;
        }
        pos = prev;
    }
    while pos > 0 {
        let prev = prev_char_boundary(s, pos);
        if s[prev..pos].chars().all(char::is_whitespace) {
            break;
        }
        pos = prev;
    }
    pos
}

pub(crate) fn next_word_boundary(s: &str, idx: usize) -> usize {
    let mut pos = idx.min(s.len());
    let len = s.len();
    while pos < len {
        let next = next_char_boundary(s, pos);
        if !s[pos..next].chars().all(char::is_whitespace) {
            break;
        }
        pos = next;
    }
    while pos < len {
        let next = next_char_boundary(s, pos);
        if s[pos..next].chars().all(char::is_whitespace) {
            break;
        }
        pos = next;
    }
    pos
}

/// Moves `cursor` up or down by one logical line (`\n`-delimited), preserving column offset.
/// Returns `None` if already on the first line (when `up`) or last line (when `!up`).
pub(crate) fn move_cursor_vertical(s: &str, cursor: usize, up: bool) -> Option<usize> {
    let clamped = cursor.min(s.len());
    let line_start = s[..clamped].rfind('\n').map_or(0, |i| i + 1);
    let col = s[line_start..clamped].chars().count();

    if up {
        if line_start == 0 {
            return None;
        }
        let prev_end = line_start - 1;
        let prev_start = s[..prev_end].rfind('\n').map_or(0, |i| i + 1);
        Some(byte_offset_at_col(s, prev_start, prev_end, col))
    } else {
        let line_end = s[clamped..].find('\n').map(|rel| clamped + rel)?;
        let next_start = line_end + 1;
        let next_end = s[next_start..]
            .find('\n')
            .map_or(s.len(), |rel| next_start + rel);
        Some(byte_offset_at_col(s, next_start, next_end, col))
    }
}

fn byte_offset_at_col(s: &str, start: usize, end: usize, col: usize) -> usize {
    s[start..end]
        .char_indices()
        .nth(col)
        .map_or(end, |(rel, _)| start + rel)
}

#[cfg(test)]
mod tests {
    use super::{move_cursor_vertical, next_word_boundary, prev_word_boundary};

    #[test]
    fn word_boundaries_skip_spaces_and_words() {
        let s = "hello   world  foo";
        assert_eq!(prev_word_boundary(s, s.len()), 15);
        assert_eq!(prev_word_boundary(s, 15), 8);
        assert_eq!(prev_word_boundary(s, 8), 0);
        assert_eq!(next_word_boundary(s, 0), 5);
        assert_eq!(next_word_boundary(s, 5), 13);
        assert_eq!(next_word_boundary(s, 13), s.len());
    }

    #[test]
    fn vertical_movement_preserves_column_and_stops_at_edges() {
        let s = "first\nsecond line\nend";
        // From 'c' in "second" (line 2, col 2) -> up to 'r' in "first" (col 2).
        let pos = 6 + 2;
        assert_eq!(move_cursor_vertical(s, pos, true), Some(2));
        assert_eq!(move_cursor_vertical(s, 2, true), None);
        // Down from col 8 in "second line" clamps to end of "end".
        assert_eq!(move_cursor_vertical(s, 6 + 8, false), Some(s.len()));
        assert_eq!(move_cursor_vertical(s, s.len(), false), None);
    }
}
