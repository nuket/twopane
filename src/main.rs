use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
    Terminal,
};

#[derive(PartialEq)]
enum Focus {
    Tree,
    Content,
}
use std::{
    collections::VecDeque,
    error::Error,
    fs,
    io::{self, Write},
    path::PathBuf,
};

struct App {
    files: Vec<(PathBuf, usize)>, // (path, depth)
    list_state: ListState,
    file_content: String,
    current_dir: PathBuf,
    focus: Focus,
    content_scroll: u16,
    is_image: bool,
    hex_view: bool,
    file_bytes: Vec<u8>,
    // LRU cache of encoded images: (path, cols, rows, base64_data, img_w, img_h).
    // cols/rows are included so a terminal resize triggers re-encoding at the new size.
    // Most-recently-used entry is at the back; oldest is at the front (evicted first).
    image_cache: VecDeque<(PathBuf, u16, u16, String, u32, u32)>,
}

impl App {
    fn new() -> Result<App, Box<dyn Error>> {
        let current_dir = std::env::current_dir()?;
        let mut app = App {
            files: Vec::new(),
            list_state: ListState::default(),
            file_content: String::new(),
            current_dir,
            focus: Focus::Tree,
            content_scroll: 0,
            is_image: false,
            hex_view: false,
            file_bytes: Vec::new(),
            image_cache: VecDeque::new(),
        };
        app.load_directory()?;
        if !app.files.is_empty() {
            app.list_state.select(Some(0));
            app.load_file_content();
        }
        Ok(app)
    }

    fn load_directory(&mut self) -> Result<(), Box<dyn Error>> {
        self.files.clear();
        
        let mut entries: Vec<(PathBuf, usize)> = Vec::new();
        
        // Recursively load directory contents up to max_depth
        self.load_directory_recursive(&self.current_dir.clone(), 0, 3, &mut entries)?;
        
        self.files = entries;
        Ok(())
    }
    
    fn load_directory_recursive(
        &self,
        path: &PathBuf,
        current_depth: usize,
        max_depth: usize,
        entries: &mut Vec<(PathBuf, usize)>,
    ) -> Result<(), Box<dyn Error>> {
        if current_depth > max_depth {
            return Ok(());
        }
        
        let mut dir_entries: Vec<_> = fs::read_dir(path)?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .collect();
        
        dir_entries.sort_by(|a, b| {
            match (a.is_dir(), b.is_dir()) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                _ => a.file_name().cmp(&b.file_name()),
            }
        });
        
        for entry in dir_entries {
            entries.push((entry.clone(), current_depth));
            
            // Recursively load subdirectories
            if entry.is_dir() && current_depth < max_depth {
                let _ = self.load_directory_recursive(&entry, current_depth + 1, max_depth, entries);
            }
        }
        
        Ok(())
    }

    fn next(&mut self) {
        let i = match self.list_state.selected() {
            Some(i) => {
                if i >= self.files.len() - 1 {
                    0
                } else {
                    i + 1
                }
            }
            None => 0,
        };
        self.list_state.select(Some(i));
        self.load_file_content();
    }

    fn previous(&mut self) {
        let i = match self.list_state.selected() {
            Some(i) => {
                if i == 0 {
                    self.files.len() - 1
                } else {
                    i - 1
                }
            }
            None => 0,
        };
        self.list_state.select(Some(i));
        self.load_file_content();
    }

    fn page_down(&mut self, page_size: usize) {
        let i = match self.list_state.selected() {
            Some(i) => {
                let next = i + page_size;
                if next >= self.files.len() {
                    self.files.len() - 1
                } else {
                    next
                }
            }
            None => 0,
        };
        self.list_state.select(Some(i));
        self.load_file_content();
    }

    fn page_up(&mut self, page_size: usize) {
        let i = match self.list_state.selected() {
            Some(i) => {
                if i < page_size {
                    0
                } else {
                    i - page_size
                }
            }
            None => 0,
        };
        self.list_state.select(Some(i));
        self.load_file_content();
    }

    fn load_file_content(&mut self) {
        if let Some(i) = self.list_state.selected() {
            if let Some((path, _)) = self.files.get(i) {
                if path.is_file() {
                    let ext = path.extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.to_lowercase())
                        .unwrap_or_default();
                    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "tiff" | "tif") {
                        self.is_image = true;
                        self.file_content = String::new();
                        self.file_bytes = fs::read(path).unwrap_or_default();
                    } else {
                        self.is_image = false;
                        match fs::read(path) {
                            Ok(bytes) => {
                                self.file_content = String::from_utf8_lossy(&bytes)
                                    .replace('\t', "    ");
                                self.file_bytes = bytes;
                            }
                            Err(e) => {
                                self.file_content = format!("Error reading file: {}", e);
                                self.file_bytes = Vec::new();
                            }
                        }
                    }
                } else if path.is_dir() {
                    self.is_image = false;
                    self.file_content = format!("[Directory: {}]", path.display());
                    self.file_bytes = Vec::new();
                }
                self.content_scroll = 0;
            }
        }
    }

    fn hex_content(&self) -> String {
        let mut out = String::new();
        for (i, chunk) in self.file_bytes.chunks(16).enumerate() {
            out.push_str(&format!("{:08x}  ", i * 16));
            for j in 0..16 {
                if j == 8 { out.push(' '); }
                if j < chunk.len() {
                    out.push_str(&format!("{:02x} ", chunk[j]));
                } else {
                    out.push_str("   ");
                }
            }
            out.push_str(" |");
            for &b in chunk {
                out.push(if b.is_ascii_graphic() || b == b' ' { b as char } else { '.' });
            }
            out.push_str("|\n");
        }
        out
    }

    fn content_line_count(&self, panel_width: u16) -> u16 {
        if self.hex_view {
            ((self.file_bytes.len() + 15) / 16) as u16
        } else if panel_width == 0 {
            self.file_content.lines().count() as u16
        } else {
            let width = panel_width as usize;
            self.file_content
                .lines()
                .map(|line| {
                    let len = line.chars().count();
                    if len == 0 { 1 } else { (len + width - 1) / width }
                })
                .sum::<usize>() as u16
        }
    }

    fn scroll_content_down(&mut self, amount: u16, panel_height: u16, panel_width: u16) {
        let max_scroll = self.content_line_count(panel_width).saturating_sub(panel_height);
        self.content_scroll = self.content_scroll.saturating_add(amount).min(max_scroll);
    }

    fn scroll_content_up(&mut self, amount: u16) {
        self.content_scroll = self.content_scroll.saturating_sub(amount);
    }

    fn scroll_content_to_top(&mut self) {
        self.content_scroll = 0;
    }

    fn scroll_content_to_bottom(&mut self, panel_height: u16, panel_width: u16) {
        self.content_scroll = self.content_line_count(panel_width).saturating_sub(panel_height);
    }

    fn enter_directory(&mut self) -> Result<(), Box<dyn Error>> {
        if let Some(i) = self.list_state.selected() {
            if let Some((path, _)) = self.files.get(i) {
                if path.is_dir() {
                    self.current_dir = path.clone();
                    self.load_directory()?;
                    self.list_state.select(Some(0));
                    self.load_file_content();
                }
            }
        }
        Ok(())
    }

    fn go_up_directory(&mut self) -> Result<(), Box<dyn Error>> {
        if let Some(parent) = self.current_dir.parent() {
            self.current_dir = parent.to_path_buf();
            self.load_directory()?;
            self.list_state.select(Some(0));
            self.load_file_content();
        }
        Ok(())
    }
}

fn display_kitty_image(
    path: &PathBuf,
    area: ratatui::layout::Rect,
    cache: &mut VecDeque<(PathBuf, u16, u16, String, u32, u32)>,
) -> Result<(), Box<dyn Error>> {
    use base64::{Engine as _, engine::general_purpose};

    let x = area.x + 1;
    let y = area.y + 1;
    let cols = area.width.saturating_sub(2);
    let rows = area.height.saturating_sub(2);

    if cols == 0 || rows == 0 {
        return Ok(());
    }

    // Look up the entry in the LRU cache.
    let cache_pos = cache.iter().position(|(p, c, r, _, _, _)| p == path && *c == cols && *r == rows);

    if let Some(pos) = cache_pos {
        // Move the hit entry to the back (most-recently-used position).
        let entry = cache.remove(pos).unwrap();
        cache.push_back(entry);
    } else {
        // Cache miss: decode, scale, and encode the image.
        let img = image::open(path)?;
        // Terminal cells are roughly 8×16 pixels; scale image to fit the panel.
        let img = img.resize(cols as u32 * 8, rows as u32 * 16, image::imageops::FilterType::Lanczos3);
        let rgba = img.to_rgba8();
        let (img_w, img_h) = rgba.dimensions();
        let encoded = general_purpose::STANDARD.encode(rgba.into_raw());
        if cache.len() == 10 {
            cache.pop_front(); // evict least-recently-used
        }
        cache.push_back((path.clone(), cols, rows, encoded, img_w, img_h));
    }

    let (_, _, _, encoded, img_w, img_h) = cache.back().unwrap();
    let (img_w, img_h) = (*img_w, *img_h);
    let encoded_bytes = encoded.as_bytes();

    let mut stdout = io::stdout();

    // Clear any previously displayed Kitty images
    write!(stdout, "\x1b_Ga=d,d=A\x1b\\")?;

    // Position cursor at top-left of content area (inside border)
    execute!(stdout, crossterm::cursor::MoveTo(x, y))?;

    // Transmit image in chunks of 4096 base64 characters
    let total = encoded_bytes.len();
    let mut offset = 0;
    let mut first = true;

    while offset < total {
        let end = (offset + 4096).min(total);
        let chunk = std::str::from_utf8(&encoded_bytes[offset..end])?;
        let m = if end < total { 1 } else { 0 };

        if first {
            write!(stdout, "\x1b_Ga=T,f=32,s={},v={},c={},r={},m={};{}\x1b\\",
                   img_w, img_h, cols, rows, m, chunk)?;
            first = false;
        } else {
            write!(stdout, "\x1b_Gm={};{}\x1b\\", m, chunk)?;
        }

        offset = end;
    }

    stdout.flush()?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let app = App::new();
    let res = run_app(&mut terminal, app);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        println!("Error: {:?}", err);
    }

    Ok(())
}

fn run_app<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    app: Result<App, Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> 
where
    <B as ratatui::backend::Backend>::Error: 'static,
{
    let mut app = app?;
    let mut left_panel_height: usize = 20; // Default page size
    let mut right_panel_height: u16 = 20; // Default content page size
    let mut right_panel_width: u16 = 80; // Default content panel width
    let mut content_area = ratatui::layout::Rect::default();
    let mut prev_was_image = false;

    loop {
        terminal.draw(|f| {
            let chunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(30), Constraint::Percentage(70)].as_ref())
                .split(f.area());

            let tree_focused = app.focus == Focus::Tree;

            let items: Vec<ListItem> = app
                .files
                .iter()
                .map(|(path, depth)| {
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("?");
                    let prefix = if path.is_dir() { "📁 " } else { "📄 " };
                    let indent = "  ".repeat(*depth);
                    ListItem::new(Line::from(vec![
                        Span::raw(indent),
                        Span::raw(prefix),
                        Span::raw(name),
                    ]))
                })
                .collect();

            let tree_border_style = if tree_focused {
                Style::default().fg(Color::Red)
            } else {
                Style::default()
            };

            let items = List::new(items)
                .block(Block::default()
                    .borders(Borders::ALL)
                    .border_style(tree_border_style)
                    .title(format!(" {} ", app.current_dir.display())))
                .highlight_style(
                    Style::default()
                        .bg(Color::Blue)
                        .add_modifier(Modifier::BOLD),
                )
                .highlight_symbol(">> ");

            f.render_stateful_widget(items, chunks[0], &mut app.list_state);

            let content_border_style = if !tree_focused {
                Style::default().fg(Color::Red)
            } else {
                Style::default()
            };

            let tab_normal = Style::default();
            let tab_active = Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD);
            let title = Line::from(vec![
                Span::styled(" File Content ", if !app.hex_view { tab_active } else { tab_normal }),
                Span::raw("│"),
                Span::styled(" Hex View (Toggle with F4) ", if app.hex_view { tab_active } else { tab_normal }),
            ]);

            let content_block = Block::default()
                .borders(Borders::ALL)
                .border_style(content_border_style)
                .title(title);

            if app.is_image && !app.hex_view {
                f.render_widget(content_block, chunks[1]);
            } else {
                let text = if app.hex_view {
                    app.hex_content()
                } else {
                    app.file_content.clone()
                };
                let content = Paragraph::new(text)
                    .block(content_block)
                    .wrap(Wrap { trim: false })
                    .scroll((app.content_scroll, 0));
                f.render_widget(content, chunks[1]);
            }

            // Update panel heights and content area for page size / image placement
            left_panel_height = chunks[0].height.saturating_sub(2) as usize;
            right_panel_height = chunks[1].height.saturating_sub(2);
            right_panel_width = chunks[1].width.saturating_sub(2);
            content_area = chunks[1];
        })?;

        let show_kitty = app.is_image && !app.hex_view;
        if show_kitty {
            if let Some(i) = app.list_state.selected() {
                if let Some((path, _)) = app.files.get(i) {
                    display_kitty_image(path, content_area, &mut app.image_cache)?;
                }
            }
        } else if prev_was_image {
            let mut stdout = io::stdout();
            write!(stdout, "\x1b_Ga=d,d=A\x1b\\")?;
            stdout.flush()?;
        }
        prev_was_image = show_kitty;

        if let Event::Key(key) = event::read()? {
            match key.code {
                KeyCode::Char('q') => return Ok(()),
                KeyCode::F(4) => {
                    app.hex_view = !app.hex_view;
                    app.content_scroll = 0;
                }
                KeyCode::Tab => {
                    app.focus = if app.focus == Focus::Tree {
                        Focus::Content
                    } else {
                        Focus::Tree
                    };
                }
                KeyCode::Down | KeyCode::Char('j') if app.focus == Focus::Tree => app.next(),
                KeyCode::Up | KeyCode::Char('k') if app.focus == Focus::Tree => app.previous(),
                KeyCode::PageDown => {
                    if app.focus == Focus::Tree {
                        app.page_down(left_panel_height);
                    } else {
                        app.scroll_content_down(right_panel_height, right_panel_height, right_panel_width);
                    }
                }
                KeyCode::PageUp => {
                    if app.focus == Focus::Tree {
                        app.page_up(left_panel_height);
                    } else {
                        app.scroll_content_up(right_panel_height);
                    }
                }
                KeyCode::Home if app.focus == Focus::Tree => {
                    app.list_state.select(Some(0));
                    app.load_file_content();
                }
                KeyCode::End if app.focus == Focus::Tree => {
                    app.list_state.select(Some(app.files.len() - 1));
                    app.load_file_content();
                }
                KeyCode::Home if app.focus == Focus::Content => app.scroll_content_to_top(),
                KeyCode::End if app.focus == Focus::Content => app.scroll_content_to_bottom(right_panel_height, right_panel_width),
                KeyCode::Enter => app.enter_directory()?,
                KeyCode::Backspace | KeyCode::Char('h') => app.go_up_directory()?,
                _ => {}
            }
        }
    }
}
