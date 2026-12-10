//! The notebook's text: logical lines, a cursor, word wrap to a fixed number of columns (the page uses a
//! fixed-pitch font) and a scroll position in wrapped rows. No Windows calls here, so it is tested on the host.

/// Most characters the notebook holds (about 60 pages of the page); typing past it does nothing.
pub const MAX_CHARS: usize = 200_000;

#[derive(Debug, Clone)]
pub struct Editor {
    lines: Vec<Vec<char>>,
    line: usize,
    col: usize,
    /// Column wanted by Up / Down (kept across short rows), in wrapped-row columns.
    want: Option<usize>,
    /// First wrapped row shown.
    pub top: usize,
    cols: usize,
    rows: usize,
    pub dirty: bool,
    chars: usize,
}

impl Editor {
    pub fn new(text: &str, cols: usize, rows: usize) -> Self {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut lines: Vec<Vec<char>> = text
            .split('\n')
            .map(|l| {
                l.chars()
                    .map(|c| if c == '\t' { ' ' } else { c })
                    .filter(|c| !c.is_control())
                    .collect()
            })
            .collect();
        if lines.is_empty() {
            lines.push(Vec::new());
        }
        let chars = lines.iter().map(|l| l.len() + 1).sum();
        let mut e = Editor {
            lines,
            line: 0,
            col: 0,
            want: None,
            top: 0,
            cols: cols.max(8),
            rows: rows.max(1),
            dirty: false,
            chars,
        };
        // Open at the end, where the next note goes.
        e.end_of_text();
        e
    }

    pub fn text(&self) -> String {
        self.lines
            .iter()
            .map(|l| l.iter().collect::<String>())
            .collect::<Vec<_>>()
            .join("\r\n")
    }

    pub fn cursor(&self) -> (usize, usize) {
        (self.line, self.col)
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    /// Starts of the wrapped rows of `line` (the first is 0). A row breaks after the last space that fits, or at
    /// `cols` characters when a word is longer than the row.
    fn starts(&self, line: usize) -> Vec<usize> {
        wrap(&self.lines[line], self.cols)
    }

    /// (row index within the line, column within the row) of the cursor.
    fn row_of(&self) -> (usize, usize) {
        let s = self.starts(self.line);
        let r = s.iter().rposition(|&st| st <= self.col).unwrap_or(0);
        (r, self.col - s[r])
    }

    /// Last cursor column that stays on row `r` of `line`.
    fn row_end(&self, line: usize, s: &[usize], r: usize) -> usize {
        if r + 1 < s.len() {
            s[r + 1] - 1
        } else {
            self.lines[line].len()
        }
    }

    /// Wrapped row of the cursor counted from the top of the text.
    pub fn cursor_row(&self) -> usize {
        (0..self.line).map(|l| self.starts(l).len()).sum::<usize>() + self.row_of().0
    }

    pub fn cursor_x(&self) -> usize {
        self.row_of().1
    }

    pub fn total_rows(&self) -> usize {
        (0..self.lines.len()).map(|l| self.starts(l).len()).sum()
    }

    /// The wrapped rows from `top`, at most `rows` of them.
    pub fn visible(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut row = 0usize;
        for (l, chars) in self.lines.iter().enumerate() {
            let s = self.starts(l);
            for (r, &st) in s.iter().enumerate() {
                if row >= self.top && out.len() < self.rows {
                    let end = if r + 1 < s.len() {
                        s[r + 1]
                    } else {
                        chars.len()
                    };
                    out.push(chars[st..end].iter().collect());
                }
                row += 1;
            }
            if out.len() >= self.rows {
                break;
            }
        }
        out
    }

    fn scroll_to_cursor(&mut self) {
        let r = self.cursor_row();
        if r < self.top {
            self.top = r;
        } else if r >= self.top + self.rows {
            self.top = r + 1 - self.rows;
        }
    }

    /// Scrolls by `n` rows (wheel), keeping the cursor where it is.
    pub fn scroll(&mut self, n: isize) {
        let max = self.total_rows().saturating_sub(self.rows);
        self.top = (self.top as isize + n).clamp(0, max as isize) as usize;
    }

    fn edited(&mut self) {
        self.dirty = true;
        self.want = None;
        self.scroll_to_cursor();
    }

    pub fn insert(&mut self, c: char) {
        if c.is_control() || self.chars >= MAX_CHARS {
            return;
        }
        self.lines[self.line].insert(self.col, c);
        self.col += 1;
        self.chars += 1;
        self.edited();
    }

    pub fn insert_str(&mut self, s: &str) {
        let s = s.replace("\r\n", "\n").replace('\r', "\n");
        for c in s.chars() {
            match c {
                '\n' => self.newline(),
                '\t' => self.insert(' '),
                c => self.insert(c),
            }
        }
    }

    pub fn newline(&mut self) {
        if self.chars >= MAX_CHARS {
            return;
        }
        let rest = self.lines[self.line].split_off(self.col);
        self.lines.insert(self.line + 1, rest);
        self.line += 1;
        self.col = 0;
        self.chars += 1;
        self.edited();
    }

    pub fn backspace(&mut self) {
        if self.col > 0 {
            self.col -= 1;
            self.lines[self.line].remove(self.col);
        } else if self.line > 0 {
            let cur = self.lines.remove(self.line);
            self.line -= 1;
            self.col = self.lines[self.line].len();
            self.lines[self.line].extend(cur);
        } else {
            return;
        }
        self.chars -= 1;
        self.edited();
    }

    pub fn delete(&mut self) {
        if self.col < self.lines[self.line].len() {
            self.lines[self.line].remove(self.col);
        } else if self.line + 1 < self.lines.len() {
            let next = self.lines.remove(self.line + 1);
            self.lines[self.line].extend(next);
        } else {
            return;
        }
        self.chars -= 1;
        self.edited();
    }

    fn moved(&mut self) {
        self.want = None;
        self.scroll_to_cursor();
    }

    pub fn left(&mut self) {
        if self.col > 0 {
            self.col -= 1;
        } else if self.line > 0 {
            self.line -= 1;
            self.col = self.lines[self.line].len();
        }
        self.moved();
    }

    pub fn right(&mut self) {
        if self.col < self.lines[self.line].len() {
            self.col += 1;
        } else if self.line + 1 < self.lines.len() {
            self.line += 1;
            self.col = 0;
        }
        self.moved();
    }

    pub fn home(&mut self) {
        let s = self.starts(self.line);
        self.col = s[self.row_of().0];
        self.moved();
    }

    pub fn end(&mut self) {
        let s = self.starts(self.line);
        self.col = self.row_end(self.line, &s, self.row_of().0);
        self.moved();
    }

    pub fn start_of_text(&mut self) {
        self.line = 0;
        self.col = 0;
        self.moved();
    }

    pub fn end_of_text(&mut self) {
        self.line = self.lines.len() - 1;
        self.col = self.lines[self.line].len();
        self.moved();
    }

    /// Up (`-1`) or down (`+1`) one wrapped row, keeping the column.
    fn vertical(&mut self, dir: isize) {
        let (r, x) = self.row_of();
        let want = *self.want.get_or_insert(x);
        let (line, row) = if dir < 0 {
            if r > 0 {
                (self.line, r - 1)
            } else if self.line > 0 {
                (self.line - 1, self.starts(self.line - 1).len() - 1)
            } else {
                self.col = 0;
                self.scroll_to_cursor();
                return;
            }
        } else if r + 1 < self.starts(self.line).len() {
            (self.line, r + 1)
        } else if self.line + 1 < self.lines.len() {
            (self.line + 1, 0)
        } else {
            self.col = self.lines[self.line].len();
            self.scroll_to_cursor();
            return;
        };
        let s = self.starts(line);
        self.line = line;
        self.col = (s[row] + want).min(self.row_end(line, &s, row));
        self.scroll_to_cursor();
    }

    pub fn up(&mut self) {
        self.vertical(-1);
    }

    pub fn down(&mut self) {
        self.vertical(1);
    }

    pub fn page_up(&mut self) {
        for _ in 0..self.rows.saturating_sub(1).max(1) {
            self.vertical(-1);
        }
    }

    pub fn page_down(&mut self) {
        for _ in 0..self.rows.saturating_sub(1).max(1) {
            self.vertical(1);
        }
    }
}

/// Row starts of one line wrapped at `cols` columns.
pub fn wrap(line: &[char], cols: usize) -> Vec<usize> {
    let mut starts = vec![0];
    let mut st = 0;
    while line.len() - st > cols {
        // Break after the last space within the row (the space stays at the row's end).
        let end = (st + 1..=st + cols)
            .rev()
            .find(|&j| line[j - 1] == ' ')
            .unwrap_or(st + cols);
        starts.push(end);
        st = end;
    }
    starts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chars(s: &str) -> Vec<char> {
        s.chars().collect()
    }

    #[test]
    fn wraps_at_spaces() {
        assert_eq!(wrap(&chars("hello world again"), 10), vec![0, 6, 12]);
        assert_eq!(wrap(&chars("abcdefghij"), 4), vec![0, 4, 8]);
        assert_eq!(wrap(&chars(""), 4), vec![0]);
        assert_eq!(wrap(&chars("abcd"), 4), vec![0]);
    }

    #[test]
    fn opens_at_end_and_round_trips() {
        let e = Editor::new("one\r\ntwo\nthree", 20, 5);
        assert_eq!(e.cursor(), (2, 5));
        assert_eq!(e.text(), "one\r\ntwo\r\nthree");
        assert!(!e.dirty);
    }

    #[test]
    fn typing_and_lines() {
        let mut e = Editor::new("", 20, 5);
        e.insert_str("ab\ncd");
        assert_eq!(e.text(), "ab\r\ncd");
        e.start_of_text();
        e.end();
        e.delete();
        assert_eq!(e.text(), "abcd");
        e.backspace();
        assert_eq!(e.text(), "acd");
        e.home();
        e.backspace();
        assert_eq!(e.text(), "acd");
        assert!(e.dirty);
    }

    #[test]
    fn up_down_keep_column() {
        let mut e = Editor::new("abcdef\nab\nabcdef", 20, 5);
        assert_eq!(e.cursor(), (2, 6));
        e.up();
        assert_eq!(e.cursor(), (1, 2));
        e.up();
        assert_eq!(e.cursor(), (0, 6));
        e.down();
        e.down();
        assert_eq!(e.cursor(), (2, 6));
        e.down();
        assert_eq!(e.cursor(), (2, 6));
    }

    #[test]
    fn wrapped_rows() {
        // "hello world again" at 10 columns: "hello " "world " "again".
        let mut e = Editor::new("hello world again", 10, 2);
        assert_eq!(e.total_rows(), 3);
        assert_eq!(e.cursor_row(), 2);
        assert_eq!(e.top, 1);
        assert_eq!(e.visible(), vec!["world ".to_string(), "again".to_string()]);
        e.up();
        assert_eq!(e.cursor(), (0, 11));
        e.home();
        assert_eq!(e.cursor(), (0, 6));
        e.end();
        assert_eq!(e.cursor(), (0, 11));
        e.up();
        e.up();
        assert_eq!(e.cursor_row(), 0);
        assert_eq!(e.top, 0);
    }

    #[test]
    fn size_cap() {
        let mut e = Editor::new(&"x".repeat(MAX_CHARS), 80, 5);
        e.insert('y');
        e.newline();
        assert!(!e.dirty);
    }

    #[test]
    fn controls_dropped() {
        let e = Editor::new("a\tb\u{7}c", 20, 5);
        assert_eq!(e.text(), "a bc");
    }
}
