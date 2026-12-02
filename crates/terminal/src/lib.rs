use alacritty_terminal::{
    event::{Event, EventListener},
    grid::{Dimensions, Scroll},
    index::{Column, Line, Point},
    selection::{Selection, SelectionType},
    term::{cell::Flags, Config, TermMode},
    vte::ansi::{self, Color, CursorShape, Handler, NamedColor, Processor, Rgb},
    Term,
};
use anyhow::{anyhow, Result};
use kiterm_pty::Pty;
use std::{
    path::Path,
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc, Mutex,
    },
};

#[derive(Clone)]
struct Listener(Sender<Event>);
impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        let _ = self.0.send(event);
    }
}
struct Size {
    cols: usize,
    rows: usize,
}
impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.cols
    }
}
struct Emulator {
    term: Term<Listener>,
    parser: Processor,
}
impl Emulator {
    fn feed(&mut self, bytes: &[u8]) {
        self.parser.advance(&mut self.term, bytes);
    }
}
#[derive(Debug, Clone)]
pub struct Cell {
    pub row: usize,
    pub col: usize,
    pub text: String,
    pub foreground: [u8; 3],
    pub background: [u8; 3],
    pub underline: bool,
    pub strikeout: bool,
    pub wide: bool,
    pub selected: bool,
}
#[derive(Debug, Clone)]
pub struct Snapshot {
    pub cols: usize,
    pub rows: usize,
    pub cells: Vec<Cell>,
    pub cursor: Option<(usize, usize)>,
    pub cursor_shape: CursorShape,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub foreground: [u8; 3],
    pub background: [u8; 3],
    pub ansi: [[u8; 3]; 16],
}
impl Default for Palette {
    fn default() -> Self {
        Self {
            foreground: [210, 215, 225],
            background: [18, 20, 26],
            ansi: [
                [29, 31, 38],
                [224, 108, 117],
                [152, 195, 121],
                [229, 192, 123],
                [97, 175, 239],
                [198, 120, 221],
                [86, 182, 194],
                [205, 210, 220],
                [92, 99, 112],
                [239, 122, 132],
                [174, 213, 143],
                [239, 209, 151],
                [126, 190, 249],
                [212, 150, 231],
                [119, 205, 216],
                [245, 245, 245],
            ],
        }
    }
}
pub struct Session {
    emulator: Arc<Mutex<Emulator>>,
    pty: Pty,
    events: Receiver<Event>,
    pub title: String,
    pub exited: Option<String>,
    size: (u16, u16),
    search_match: Option<alacritty_terminal::term::search::Match>,
    palette: Palette,
}
impl Session {
    pub fn spawn(shell: &str, directory: &Path, wake: Arc<dyn Fn() + Send + Sync>) -> Result<Self> {
        let (sender, events) = mpsc::channel();
        let emulator = Arc::new(Mutex::new(Emulator {
            term: Term::new(
                Config::default(),
                &Size { cols: 80, rows: 24 },
                Listener(sender),
            ),
            parser: Processor::new(),
        }));
        let shared = emulator.clone();
        let pty = Pty::spawn(
            shell,
            directory,
            80,
            24,
            move |bytes| {
                if let Ok(mut emulator) = shared.lock() {
                    emulator.feed(bytes);
                }
            },
            wake,
        )?;
        Ok(Self {
            emulator,
            pty,
            events,
            title: String::new(),
            exited: None,
            size: (80, 24),
            search_match: None,
            palette: Palette::default(),
        })
    }
    /// Update emulator defaults/history without restarting the PTY or clearing cells.
    pub fn configure(
        &mut self,
        palette: Palette,
        history: usize,
        shape: CursorShape,
        blinking: bool,
    ) -> Result<()> {
        self.lock()?.term.set_options(Config {
            scrolling_history: history,
            default_cursor_style: ansi::CursorStyle { shape, blinking },
            ..Config::default()
        });
        self.palette = palette;
        Ok(())
    }
    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Emulator>> {
        self.emulator
            .lock()
            .map_err(|_| anyhow!("Terminal state lock poisoned"))
    }
    pub fn awaiting_exit(&self) -> bool {
        self.exited.is_none() && self.pty.eof.load(std::sync::atomic::Ordering::Acquire)
    }
    pub fn poll(&mut self) -> Result<()> {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::PtyWrite(text) => self.pty.write(text.as_bytes())?,
                Event::Title(title) => self.title = title,
                Event::ResetTitle => self.title.clear(),
                Event::ColorRequest(index, format) => {
                    let rgb = {
                        let e = self.lock()?;
                        e.term.colors()[index].unwrap_or_else(|| palette(index, &self.palette))
                    };
                    self.pty.write(format(rgb).as_bytes())?;
                }
                Event::TextAreaSizeRequest(format) => {
                    let text = format(alacritty_terminal::event::WindowSize {
                        num_lines: self.size.1,
                        num_cols: self.size.0,
                        cell_width: 0,
                        cell_height: 0,
                    });
                    self.pty.write(text.as_bytes())?;
                }
                // OSC 52 clipboard requests intentionally disabled: untrusted programs cannot read the clipboard.
                _ => {}
            }
        }
        if let Some(status) = self.pty.poll_exit()? {
            self.exited = Some(status.into());
        }
        Ok(())
    }
    pub fn process_id(&self) -> Option<u32> {
        self.pty.process_id()
    }
    pub fn remote_destination(&self) -> Option<String> {
        kiterm_pty::remote_destination(&self.pty)
    }
    /// Literal, case-insensitive search through the active grid and scrollback.
    pub fn find(&mut self, query: &str, backwards: bool, restart: bool) -> Result<bool> {
        use alacritty_terminal::{
            index::{Direction, Side},
            term::search::RegexSearch,
        };
        if query.is_empty() {
            self.clear_search()?;
            return Ok(false);
        }
        let mut escaped = String::new();
        for c in query.chars() {
            if ".+*?()[]{}^$|\\".contains(c) {
                escaped.push('\\');
            }
            escaped.push(c);
        }
        let mut regex = RegexSearch::new(&format!("(?i:{escaped})")).map_err(|e| anyhow!("{e}"))?;
        let found = {
            let mut e = self.lock()?;
            let grid = e.term.grid();
            let top = grid.topmost_line();
            let bottom = grid.bottommost_line();
            let cols = grid.columns();
            let direction = if backwards {
                Direction::Left
            } else {
                Direction::Right
            };
            let mut origin = if !restart {
                self.search_match
                    .as_ref()
                    // Alacritty moves the selection as new output scrolls the grid.
                    .and_then(|_| e.term.selection.as_ref()?.to_range(&e.term))
                    .map(|m| if backwards { m.start } else { m.end })
            } else {
                None
            }
            .unwrap_or_else(|| Point::new(Line(-(grid.display_offset() as i32)), Column(0)));
            if !restart && self.search_match.is_some() {
                if backwards {
                    if origin.column.0 == 0 {
                        origin.line -= 1;
                        origin.column = Column(cols - 1);
                    } else {
                        origin.column.0 -= 1;
                    }
                    if origin.line < top {
                        origin.line = bottom;
                    }
                } else {
                    origin.column.0 += 1;
                    if origin.column.0 >= cols {
                        origin.column = Column(0);
                        origin.line += 1;
                    }
                    if origin.line > bottom {
                        origin.line = top;
                    }
                }
            }
            origin.line = origin.line.clamp(top, bottom);
            origin.column.0 = origin.column.0.min(cols - 1);
            let found = e
                .term
                .search_next(&mut regex, origin, direction, Side::Left, None);
            e.term.selection = found.as_ref().map(|m| {
                let mut selection = Selection::new(SelectionType::Simple, *m.start(), Side::Left);
                selection.update(*m.end(), Side::Right);
                selection
            });
            if let Some(range) = &found {
                e.term.scroll_to_point(*range.start());
            }
            found
        };
        let success = found.is_some();
        self.search_match = found;
        Ok(success)
    }
    pub fn clear_search(&mut self) -> Result<()> {
        if self.search_match.take().is_some() {
            self.lock()?.term.selection = None;
        }
        Ok(())
    }
    pub fn resize(&mut self, cols: u16, rows: u16) -> Result<()> {
        let cols = cols.max(2);
        let rows = rows.max(1);
        if self.size == (cols, rows) {
            return Ok(());
        }
        {
            // SIGWINCH output must not be parsed against the old grid dimensions.
            let mut emulator = self.lock()?;
            self.pty.resize(cols, rows)?;
            emulator.term.resize(Size {
                cols: cols.into(),
                rows: rows.into(),
            });
        }
        self.size = (cols, rows);
        Ok(())
    }
    pub fn write(&mut self, bytes: &[u8]) -> Result<()> {
        self.lock()?.term.scroll_display(Scroll::Bottom);
        self.pty.write(bytes)
    }
    pub fn paste(&mut self, text: &str) -> Result<()> {
        let text = text.replace('\u{1b}', "").replace("\r\n", "\n");
        if self.mode()?.contains(TermMode::BRACKETED_PASTE) {
            self.write(format!("\x1b[200~{text}\x1b[201~").as_bytes())
        } else {
            self.write(text.replace('\n', "\r").as_bytes())
        }
    }
    pub fn set_focused(&mut self, focused: bool) -> Result<()> {
        let changed = {
            let mut e = self.lock()?;
            let changed = e.term.is_focused != focused;
            e.term.is_focused = focused;
            changed && e.term.mode().contains(TermMode::FOCUS_IN_OUT)
        };
        if changed && self.exited.is_none() {
            self.pty
                .write(if focused { b"\x1b[I" } else { b"\x1b[O" })?;
        }
        Ok(())
    }
    pub fn mode(&self) -> Result<TermMode> {
        Ok(*self.lock()?.term.mode())
    }
    pub fn scroll(&mut self, lines: i32) -> Result<()> {
        self.lock()?.term.scroll_display(Scroll::Delta(lines));
        Ok(())
    }
    pub fn clear_scrollback(&mut self) -> Result<()> {
        self.lock()?.term.clear_screen(ansi::ClearMode::Saved);
        Ok(())
    }
    pub fn selection_start(&mut self, row: usize, col: usize) -> Result<()> {
        self.select_at(row, col, SelectionType::Simple)
    }
    /// Use the emulator's semantic and logical-line boundaries, including soft wraps.
    pub fn select_word(&mut self, row: usize, col: usize) -> Result<()> {
        self.select_at(row, col, SelectionType::Semantic)
    }
    pub fn select_line(&mut self, row: usize, col: usize) -> Result<()> {
        self.select_at(row, col, SelectionType::Lines)
    }
    fn select_at(&mut self, row: usize, col: usize, kind: SelectionType) -> Result<()> {
        self.search_match = None;
        let mut e = self.lock()?;
        let offset = e.term.grid().display_offset();
        let point = Point::new(Line(row as i32 - offset as i32), Column(col));
        e.term.selection = Some(Selection::new(
            kind,
            point,
            alacritty_terminal::index::Side::Left,
        ));
        Ok(())
    }
    pub fn selection_update(&mut self, row: usize, col: usize) -> Result<()> {
        let mut e = self.lock()?;
        let offset = e.term.grid().display_offset();
        if let Some(selection) = &mut e.term.selection {
            selection.update(
                Point::new(Line(row as i32 - offset as i32), Column(col)),
                alacritty_terminal::index::Side::Right,
            );
        }
        Ok(())
    }
    /// Only browser-safe web links; never execute arbitrary OSC 8 URI schemes.
    pub fn link_at(&self, row: usize, col: usize) -> Result<Option<String>> {
        use alacritty_terminal::{
            index::Direction,
            term::search::{RegexIter, RegexSearch},
        };
        let e = self.lock()?;
        let grid = e.term.grid();
        if row >= self.size.1 as usize || col >= grid.columns() {
            return Ok(None);
        }
        let point = Point::new(Line(row as i32 - grid.display_offset() as i32), Column(col));
        let web_link = |url: &str| {
            let rest = url
                .strip_prefix("https://")
                .or_else(|| url.strip_prefix("http://"))?;
            (!rest.is_empty()
                && !rest.starts_with('/')
                && !url.chars().any(|c| c.is_control() || c.is_whitespace()))
            .then(|| url.to_owned())
        };
        if let Some(link) = grid[point].hyperlink() {
            return Ok(web_link(link.uri()));
        }
        // Bound inspection even for pathological output without a logical newline.
        let mut start = e.term.line_search_left(point);
        let mut end = e.term.line_search_right(point);
        start.line = start.line.max(point.line - 64);
        end.line = end.line.min(point.line + 64);
        let mut regex = RegexSearch::new(r#"https?://[^\s<>"'`]+"#).map_err(|e| anyhow!("{e}"))?;
        for range in RegexIter::new(start, end, Direction::Right, &e.term, &mut regex) {
            if !range.contains(&point) {
                continue;
            }
            let mut url = e.term.bounds_to_string(*range.start(), *range.end());
            loop {
                let Some(last) = url.chars().last() else {
                    break;
                };
                let unbalanced = match last {
                    ')' => Some('('),
                    ']' => Some('['),
                    '}' => Some('{'),
                    _ => None,
                }
                .is_some_and(|open| url.matches(last).count() > url.matches(open).count());
                if ".,;:!?".contains(last) || unbalanced {
                    url.pop();
                } else {
                    break;
                }
            }
            return Ok(web_link(&url));
        }
        Ok(None)
    }
    pub fn selected_text(&self) -> Result<Option<String>> {
        Ok(self.lock()?.term.selection_to_string())
    }
    pub fn snapshot(&self) -> Result<Snapshot> {
        let e = self.lock()?;
        let content = e.term.renderable_content();
        let offset = content.display_offset;
        let cursor_row = content.cursor.point.line.0 + offset as i32;
        let cursor = (content.cursor.shape != CursorShape::Hidden
            && cursor_row >= 0
            && cursor_row < self.size.1 as i32)
            .then_some((cursor_row.max(0) as usize, content.cursor.point.column.0));
        let selection = content.selection;
        let mut cells = Vec::with_capacity(self.size.0 as usize * self.size.1 as usize);
        for indexed in content.display_iter {
            let row = indexed.point.line.0 + offset as i32;
            if row < 0 || row >= self.size.1 as i32 {
                continue;
            }
            let c = indexed.cell;
            if c.flags
                .intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
            {
                continue;
            }
            let resolve = |color: Color| -> [u8; 3] {
                let rgb = match color {
                    Color::Spec(rgb) => rgb,
                    Color::Indexed(i) => content.colors[i as usize]
                        .unwrap_or_else(|| palette(i as usize, &self.palette)),
                    Color::Named(name) => content.colors[name as usize]
                        .unwrap_or_else(|| palette(name as usize, &self.palette)),
                };
                [rgb.r, rgb.g, rgb.b]
            };
            let mut foreground = resolve(c.fg);
            let mut background = resolve(c.bg);
            if c.flags.contains(Flags::INVERSE) {
                std::mem::swap(&mut foreground, &mut background);
            }
            if c.flags.contains(Flags::DIM) {
                foreground = foreground.map(|v| (v as f32 * 0.65) as u8);
            }
            let mut text = if c.flags.contains(Flags::HIDDEN) {
                " ".into()
            } else {
                c.c.to_string()
            };
            if let Some(extra) = c.zerowidth() {
                text.extend(extra.iter());
            }
            let selected = selection
                .as_ref()
                .is_some_and(|s| s.contains(indexed.point));
            cells.push(Cell {
                row: row as usize,
                col: indexed.point.column.0,
                text,
                foreground,
                background,
                underline: c
                    .flags
                    .intersects(Flags::UNDERLINE | Flags::DOUBLE_UNDERLINE),
                strikeout: c.flags.contains(Flags::STRIKEOUT),
                wide: c.flags.contains(Flags::WIDE_CHAR),
                selected,
            });
        }
        Ok(Snapshot {
            cols: self.size.0.into(),
            rows: self.size.1.into(),
            cells,
            cursor,
            cursor_shape: content.cursor.shape,
        })
    }
}
pub use alacritty_terminal::term::TermMode as Mode;
pub use alacritty_terminal::vte::ansi::CursorShape as CursorStyle;
fn palette(index: usize, colors: &Palette) -> Rgb {
    let [r, g, b] = match index {
        0..=15 => colors.ansi[index],
        16..=231 => {
            let n = index - 16;
            let v = |n: usize| if n == 0 { 0 } else { (55 + n * 40) as u8 };
            [v(n / 36), v(n / 6 % 6), v(n % 6)]
        }
        232..=255 => [8 + ((index - 232) * 10) as u8; 3],
        n if n == NamedColor::Background as usize => colors.background,
        n if (NamedColor::DimBlack as usize..=NamedColor::DimWhite as usize).contains(&n) => {
            colors.ansi[n - NamedColor::DimBlack as usize].map(|v| (v as f32 * 0.65) as u8)
        }
        n if n == NamedColor::DimForeground as usize => {
            colors.foreground.map(|v| (v as f32 * 0.65) as u8)
        }
        _ => colors.foreground,
    };
    Rgb { r, g, b }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parser_streaming_utf8_ansi_and_alternate_screen() {
        let (sender, _) = mpsc::channel();
        let mut e = Emulator {
            term: Term::new(
                Config::default(),
                &Size { cols: 80, rows: 24 },
                Listener(sender),
            ),
            parser: Processor::new(),
        };
        e.feed(b"\x1b[31mR\x1b[0m ");
        for byte in "é界".as_bytes() {
            e.feed(&[*byte]);
        }
        assert_eq!(e.term.grid()[Point::new(Line(0), Column(0))].c, 'R');
        assert_eq!(e.term.grid()[Point::new(Line(0), Column(2))].c, 'é');
        assert_eq!(e.term.grid()[Point::new(Line(0), Column(3))].c, '界');
        e.feed(b"\x1b[?1049h");
        assert!(e.term.mode().contains(TermMode::ALT_SCREEN));
        e.feed(b"\x1b[?1049l");
        assert_eq!(e.term.grid()[Point::new(Line(0), Column(0))].c, 'R');
    }
}

#[cfg(all(test, unix))]
mod options_tests {
    use super::*;
    #[test]
    fn live_palette_history_and_cursor_defaults_preserve_the_shell_and_truecolors() {
        let mut session = Session::spawn("/bin/sh", Path::new("/tmp"), Arc::new(|| {})).unwrap();
        let pid = session.process_id();
        let palette = Palette {
            foreground: [11, 22, 33],
            background: [44, 55, 66],
            ansi: [[77, 88, 99]; 16],
        };
        session
            .configure(palette, 3, CursorShape::Underline, true)
            .unwrap();
        {
            let mut e = session.lock().unwrap();
            e.feed(b"\x1b[2J\x1b[H\x1b[31mA\x1b[38;2;1;2;3mB\x1b[0mC");
            assert_eq!(e.term.cursor_style().shape, CursorShape::Underline);
            assert!(e.term.cursor_style().blinking);
        }
        let s = session.snapshot().unwrap();
        let cell = |col| s.cells.iter().find(|c| c.row == 0 && c.col == col).unwrap();
        assert_eq!(cell(0).foreground, [77, 88, 99]);
        assert_eq!(cell(1).foreground, [1, 2, 3]);
        assert_eq!(cell(2).foreground, [11, 22, 33]);
        assert_eq!(cell(2).background, [44, 55, 66]);
        assert_eq!(session.process_id(), pid);
        let mut e = session.lock().unwrap();
        e.feed(b"\x1b[2 q");
        assert_eq!(
            e.term.cursor_style().shape,
            CursorShape::Block,
            "Application cursor requests must still work"
        );
        for _ in 0..80 {
            e.feed(b"line\r\n");
        }
        assert!(
            e.term.grid().total_lines() <= 27,
            "Only 3 history lines beyond 24 screen rows"
        );
    }
}

#[cfg(all(test, unix))]
mod search_tests {
    use super::*;
    #[test]
    fn finds_literal_unicode_scrollback_and_wraps_between_matches() {
        let mut session = Session::spawn("/bin/sh", Path::new("/tmp"), Arc::new(|| {})).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        session.resize(40, 4).unwrap();
        {
            let mut e = session.lock().unwrap();
            e.feed(b"\x1bc");
            e.feed(
                "first needle.[x] café\r\nsecond NEEDLE.[x] café\r\nthree\r\nfour\r\nfive\r\nsix"
                    .as_bytes(),
            );
        }
        assert!(session.find("needle.[x] café", false, true).unwrap());
        assert!(session
            .selected_text()
            .unwrap()
            .unwrap()
            .to_lowercase()
            .contains("needle.[x] café"));
        let first = session.search_match.clone().unwrap();
        assert!(session.find("needle.[x] café", false, false).unwrap());
        assert_ne!(session.search_match.as_ref().unwrap(), &first);
        assert!(session.find("needle.[x] café", false, false).unwrap());
        assert_eq!(session.search_match.as_ref().unwrap(), &first);
        assert!(session.find("needle.[x] café", true, false).unwrap());
        assert_ne!(session.search_match.as_ref().unwrap(), &first);
        // Incoming output rotates the selected match; navigation must follow it.
        session.lock().unwrap().feed(b"\\r\\nseven");
        assert!(session.find("needle.[x] café", false, false).unwrap());
        assert_eq!(
            session.selected_text().unwrap().as_deref(),
            Some("needle.[x] café")
        );
        assert!(!session.find("not in the buffer", false, true).unwrap());
        assert!(session.selected_text().unwrap().is_none());
        session.clear_search().unwrap();
    }
}

#[cfg(all(test, unix))]
mod interaction_tests {
    use super::*;
    fn session(output: &str, cols: u16) -> Session {
        let mut session = Session::spawn("/bin/sh", Path::new("/tmp"), Arc::new(|| {})).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(40));
        session.resize(cols, 6).unwrap();
        {
            let mut e = session.lock().unwrap();
            e.feed(b"\x1bc");
            e.feed(output.as_bytes());
        }
        session
    }
    #[test]
    fn word_and_line_selection_use_emulator_boundaries_and_scrollback() {
        let mut s = session("first café second\r\nlong wrapped logical line here", 20);
        s.select_word(0, 7).unwrap();
        assert_eq!(s.selected_text().unwrap().as_deref(), Some("café"));
        s.select_line(2, 2).unwrap();
        assert_eq!(
            s.selected_text().unwrap().unwrap().trim_end(),
            "long wrapped logical line here"
        );
        {
            let mut e = s.lock().unwrap();
            e.feed(b"\r\nthree\r\nfour\r\nfive\r\nsix");
        }
        s.scroll(100).unwrap();
        s.select_word(0, 7).unwrap();
        assert_eq!(s.selected_text().unwrap().as_deref(), Some("café"));
    }
    #[test]
    fn web_links_support_soft_wraps_and_osc8_but_not_executable_schemes() {
        let s = session("see (https://example.com/a_(b)).\r\n\x1b]8;;https://example.org/help\x07docs\x1b]8;;\x07\r\n\x1b]8;;file:///tmp/no\x07file\x1b]8;;\x07", 20);
        assert_eq!(
            s.link_at(1, 2).unwrap().as_deref(),
            Some("https://example.com/a_(b)")
        );
        assert_eq!(
            s.link_at(2, 1).unwrap().as_deref(),
            Some("https://example.org/help")
        );
        assert!(s.link_at(3, 1).unwrap().is_none());
        assert!(s.link_at(0, 0).unwrap().is_none());
        assert!(s.link_at(999, 999).unwrap().is_none());
    }
    #[test]
    fn decomposed_accents_stay_in_the_base_cell_and_copy_without_normalizing() {
        let mut s = session("e\u{301} a\u{308} n\u{303} áéíóú ñ ç", 40);
        let snap = s.snapshot().unwrap();
        assert_eq!(
            snap.cells
                .iter()
                .find(|c| c.row == 0 && c.col == 0)
                .unwrap()
                .text,
            "e\u{301}"
        );
        assert_eq!(
            snap.cells
                .iter()
                .find(|c| c.row == 0 && c.col == 2)
                .unwrap()
                .text,
            "a\u{308}"
        );
        s.select_word(0, 0).unwrap();
        assert_eq!(s.selected_text().unwrap().as_deref(), Some("e\u{301}"));
        assert_eq!(snap.cursor, Some((0, 15)));
    }
}
