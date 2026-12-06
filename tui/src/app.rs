use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
    Frame,
};
use serde_json::Value;

use html2text::render::RichAnnotation;

use crate::{
    api::{ApiClient, Object},
    config::normalize_language,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Login,
    Search,
    Folder,
    Details,
}

pub struct App {
    screen: Screen,
    detail_return: Screen,
    api: Option<ApiClient>,
    base_url: String,
    home_obj_id: String,
    language: String,
    username: String,
    password: String,
    login_focus: usize,
    query: String,
    editing_query: bool,
    search_results: Vec<Object>,
    search_selected: usize,
    folder_stack: Vec<Object>,
    folder_children: Vec<Object>,
    folder_selected: usize,
    folder_index_text: Option<Text<'static>>,
    folder_index_scroll: u16,
    details: Option<Object>,
    details_text: Option<Text<'static>>,
    detail_scroll: u16,
    status: String,
}

impl App {
    pub fn new(base_url: String, home_obj_id: String, language: String) -> Self {
        Self {
            screen: Screen::Login,
            detail_return: Screen::Search,
            api: None,
            base_url,
            home_obj_id,
            language,
            username: String::new(),
            password: String::new(),
            login_focus: 0,
            query: String::new(),
            editing_query: false,
            search_results: Vec::new(),
            search_selected: 0,
            folder_stack: Vec::new(),
            folder_children: Vec::new(),
            folder_selected: 0,
            folder_index_text: None,
            folder_index_scroll: 0,
            details: None,
            details_text: None,
            detail_scroll: 0,
            status: "Enter the API base URL, then log in.".to_string(),
        }
    }

    pub fn draw(&mut self, frame: &mut Frame) {
        match self.screen {
            Screen::Login => self.draw_login(frame),
            Screen::Search => self.draw_search(frame),
            Screen::Folder => self.draw_folder(frame),
            Screen::Details => self.draw_details(frame),
        }
    }

    pub fn handle_key(&mut self, key: KeyEvent) -> bool {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return true;
        }

        match self.screen {
            Screen::Login => {
                self.handle_login_key(key);
                false
            }
            Screen::Search => self.handle_search_key(key),
            Screen::Folder => self.handle_folder_key(key),
            Screen::Details => self.handle_details_key(key),
        }
    }

    fn draw_login(&self, frame: &mut Frame) {
        let area = centered_rect(70, 50, frame.area());
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .margin(1)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Min(2),
            ])
            .split(area);

        frame.render_widget(
            Block::default()
                .title(" ρBee TUI · Login ")
                .borders(Borders::ALL),
            area,
        );
        self.login_field(frame, rows[0], 0, "API URL", &self.base_url);
        self.login_field(frame, rows[1], 1, "Username", &self.username);
        self.login_field(
            frame,
            rows[2],
            2,
            "Password",
            &"*".repeat(self.password.chars().count()),
        );
        frame.render_widget(
            Paragraph::new(vec![
                Line::from("Tab/↑↓ move between fields · Enter logs in"),
                Line::from("Ctrl-C quits"),
            ]),
            rows[3],
        );
        frame.render_widget(Paragraph::new(self.status.as_str()), rows[4]);
    }

    fn login_field(&self, frame: &mut Frame, area: Rect, index: usize, label: &str, value: &str) {
        let style = if self.login_focus == index {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default()
        };
        frame.render_widget(
            Paragraph::new(format!("{label}: {value}"))
                .style(style)
                .block(Block::default().borders(Borders::BOTTOM)),
            area,
        );
    }

    fn draw_search(&mut self, frame: &mut Frame) {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Length(3),
                Constraint::Min(5),
                Constraint::Length(2),
            ])
            .split(frame.area());

        frame.render_widget(
            Paragraph::new(
                "ρBee TUI · Search  |  / query  Enter details  → open folder/content  o folder  h home  ↑↓ select  q quit",
            )
            .block(Block::default().borders(Borders::ALL)),
            rows[0],
        );
        self.draw_query(frame, rows[1]);
        draw_object_list(
            frame,
            rows[2],
            &format!(" Search results ({}) ", self.search_results.len()),
            &self.search_results,
            self.search_selected,
        );
        frame.render_widget(Paragraph::new(self.status.as_str()), rows[3]);
    }

    fn draw_folder(&mut self, frame: &mut Frame) {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Percentage(40),
                Constraint::Min(5),
                Constraint::Length(2),
            ])
            .split(frame.area());
        let path = self
            .folder_stack
            .iter()
            .map(|folder| folder.name.as_str())
            .collect::<Vec<_>>()
            .join(" / ");

        frame.render_widget(
            Paragraph::new(format!(
                "Folder: {path}  |  Enter details  → open folder/content  ← parent  o folder  Backspace parent  h home  / search  q quit"
            ))
            .block(Block::default().borders(Borders::ALL)),
            rows[0],
        );
        let index_content = self.folder_index_text.clone().unwrap_or_else(|| {
            let fallback = self
                .folder_stack
                .last()
                .map(|folder| folder.description.as_str())
                .filter(|description| !description.is_empty())
                .unwrap_or("No index page is available for this language.");
            Text::from(fallback)
        });
        frame.render_widget(
            Paragraph::new(index_content)
                .block(
                    Block::default()
                        .title(format!(" Index content ({}) · PgUp/PgDn ", self.language))
                        .borders(Borders::ALL),
                )
                .wrap(Wrap { trim: false })
                .scroll((self.folder_index_scroll, 0)),
            rows[1],
        );
        draw_object_list(
            frame,
            rows[2],
            &format!(" Contents ({}) ", self.folder_children.len()),
            &self.folder_children,
            self.folder_selected,
        );
        frame.render_widget(Paragraph::new(self.status.as_str()), rows[3]);
    }

    fn draw_query(&self, frame: &mut Frame, area: Rect) {
        let query_label = if self.editing_query {
            "Search query (Enter runs, Esc cancels)"
        } else {
            "Search query"
        };
        frame.render_widget(
            Paragraph::new(self.query.as_str())
                .style(if self.editing_query {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default()
                })
                .block(Block::default().title(query_label).borders(Borders::ALL)),
            area,
        );
    }

    fn draw_details(&self, frame: &mut Frame) {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(5),
                Constraint::Length(2),
            ])
            .split(frame.area());
        let Some(object) = self.details.as_ref() else {
            frame.render_widget(Paragraph::new("No object details loaded."), rows[1]);
            return;
        };

        frame.render_widget(
            Paragraph::new(format!("{} · {}", object.classname, object.name))
                .block(Block::default().borders(Borders::ALL)),
            rows[0],
        );
        frame.render_widget(
            Paragraph::new(
                self.details_text
                    .clone()
                    .unwrap_or_else(|| Text::from("Object content could not be rendered.")),
            )
            .block(
                Block::default()
                    .title(" Object details ")
                    .borders(Borders::ALL),
            )
            .wrap(Wrap { trim: false })
            .scroll((self.detail_scroll, 0)),
            rows[1],
        );
        frame.render_widget(
            Paragraph::new("←/Esc/Backspace back · ↑↓ scroll · →/o open folder"),
            rows[2],
        );
    }

    fn handle_login_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Tab | KeyCode::Down => self.login_focus = (self.login_focus + 1) % 3,
            KeyCode::BackTab | KeyCode::Up => self.login_focus = (self.login_focus + 2) % 3,
            KeyCode::Enter => self.login(),
            KeyCode::Backspace => self.edit_login_field(None),
            KeyCode::Char(character) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.edit_login_field(Some(character));
            }
            _ => {}
        }
    }

    fn edit_login_field(&mut self, character: Option<char>) {
        let field = match self.login_focus {
            0 => &mut self.base_url,
            1 => &mut self.username,
            _ => &mut self.password,
        };
        if let Some(character) = character {
            field.push(character);
        } else {
            field.pop();
        }
    }

    fn login(&mut self) {
        if self.username.trim().is_empty() || self.password.is_empty() {
            self.status = "Username and password are required.".to_string();
            return;
        }

        let mut api = match ApiClient::new(&self.base_url) {
            Ok(api) => api,
            Err(error) => {
                self.status = error;
                return;
            }
        };
        match api.login(self.username.trim(), &self.password) {
            Ok(()) => {
                self.password.clear();
                self.api = Some(api);
                self.screen = Screen::Search;
                self.status = "Logged in. Loading the configured home object.".to_string();
                self.load_home_object();
            }
            Err(error) => self.status = error,
        }
    }

    fn handle_search_key(&mut self, key: KeyEvent) -> bool {
        if self.editing_query {
            return self.handle_query_key(key);
        }

        match key.code {
            KeyCode::Char('q') => return true,
            KeyCode::Char('/') => self.editing_query = true,
            KeyCode::Char('r') => self.search(),
            KeyCode::Char('o') => self.open_selected_folder(),
            KeyCode::Char('h') => self.open_home_folder(),
            KeyCode::Right => self.open_selected_or_show_content(Screen::Search),
            KeyCode::Up => self.search_selected = self.search_selected.saturating_sub(1),
            KeyCode::Down => {
                if !self.search_results.is_empty() {
                    self.search_selected =
                        (self.search_selected + 1).min(self.search_results.len() - 1);
                }
            }
            KeyCode::Enter => self.open_selected_details(Screen::Search),
            _ => {}
        }
        false
    }

    fn handle_folder_key(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Char('q') => return true,
            KeyCode::Char('/') => {
                self.screen = Screen::Search;
                self.editing_query = true;
            }
            KeyCode::Char('o') => self.open_selected_folder(),
            KeyCode::Char('h') => self.open_home_folder(),
            KeyCode::Left => self.go_to_parent_folder(),
            KeyCode::Right => self.open_selected_or_show_content(Screen::Folder),
            KeyCode::Backspace => self.go_to_parent_folder(),
            KeyCode::Up => self.folder_selected = self.folder_selected.saturating_sub(1),
            KeyCode::Down => {
                if !self.folder_children.is_empty() {
                    self.folder_selected =
                        (self.folder_selected + 1).min(self.folder_children.len() - 1);
                }
            }
            KeyCode::PageUp => {
                self.folder_index_scroll = self.folder_index_scroll.saturating_sub(5)
            }
            KeyCode::PageDown => {
                self.folder_index_scroll = self.folder_index_scroll.saturating_add(5)
            }
            KeyCode::Enter => self.open_selected_details(Screen::Folder),
            _ => {}
        }
        false
    }

    fn handle_details_key(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Char('q') => return true,
            KeyCode::Char('o') => self.open_details_folder(),
            KeyCode::Right => {
                if self
                    .details
                    .as_ref()
                    .is_some_and(|object| object.classname == "DBFolder")
                {
                    self.open_details_folder();
                }
            }
            KeyCode::Left | KeyCode::Esc | KeyCode::Backspace => {
                self.screen = self.detail_return;
                self.details = None;
                self.details_text = None;
                self.status = "Returned to the object list.".to_string();
            }
            KeyCode::Up => self.detail_scroll = self.detail_scroll.saturating_sub(1),
            KeyCode::Down => self.detail_scroll = self.detail_scroll.saturating_add(1),
            _ => {}
        }
        false
    }

    fn load_home_object(&mut self) {
        let result = match self.api.as_ref() {
            Some(api) => api.get_object(&self.home_obj_id),
            None => Err("No authenticated API client is available.".to_string()),
        };
        match result {
            Ok(object) => {
                if object.classname == "DBFolder" {
                    self.load_folder(object, true);
                } else {
                    let (content, render_error) = rendered_object_content(&object);
                    self.status = format!("Loaded home object: {}", object.name);
                    self.details = Some(object);
                    self.details_text = Some(content);
                    if let Some(error) = render_error {
                        self.status = format!("Could not render object content: {error}");
                    }
                    self.detail_return = Screen::Search;
                    self.detail_scroll = 0;
                    self.screen = Screen::Details;
                }
            }
            Err(error) => {
                self.status = format!(
                    "Logged in, but could not load home object {}: {error}",
                    self.home_obj_id
                );
            }
        }
    }

    fn open_details_folder(&mut self) {
        let Some(folder) = self.details.clone() else {
            self.status = "No object details loaded.".to_string();
            return;
        };
        self.load_folder(folder, true);
    }

    fn handle_query_key(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Enter => {
                self.editing_query = false;
                self.search();
            }
            KeyCode::Esc => self.editing_query = false,
            KeyCode::Backspace => {
                self.query.pop();
            }
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return true,
            KeyCode::Char(character) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.query.push(character);
            }
            _ => {}
        }
        false
    }

    fn search(&mut self) {
        let result = match self.api.as_ref() {
            Some(api) => api.search_objects(&self.query),
            None => Err("No authenticated API client is available.".to_string()),
        };
        match result {
            Ok(objects) => {
                self.search_selected = 0;
                self.status = format!("Loaded {} objects.", objects.len());
                self.search_results = objects;
                self.screen = Screen::Search;
            }
            Err(error) => self.status = error,
        }
    }

    fn open_selected_folder(&mut self) {
        let (folder, is_search_result) = match self.screen {
            Screen::Search => (self.search_results.get(self.search_selected).cloned(), true),
            Screen::Folder => (
                self.folder_children.get(self.folder_selected).cloned(),
                false,
            ),
            _ => return,
        };
        let Some(folder) = folder else {
            self.status = "Select a folder first.".to_string();
            return;
        };
        if folder.classname != "DBFolder" {
            self.status = "The selected object is not a folder.".to_string();
            return;
        }

        self.load_folder(folder, is_search_result);
    }

    fn open_selected_or_show_content(&mut self, return_to: Screen) {
        let object = match return_to {
            Screen::Search => self.search_results.get(self.search_selected),
            Screen::Folder => self.folder_children.get(self.folder_selected),
            _ => None,
        };
        let Some(object) = object.cloned() else {
            self.status = "Select an object first.".to_string();
            return;
        };
        if object.classname == "DBFolder" {
            self.load_folder(object, return_to == Screen::Search);
        } else {
            self.open_selected_details(return_to);
        }
    }

    fn open_home_folder(&mut self) {
        let result = match self.api.as_ref() {
            Some(api) => api.get_object(&self.home_obj_id),
            None => Err("No authenticated API client is available.".to_string()),
        };
        match result {
            Ok(folder) => self.load_folder(folder, true),
            Err(error) => self.status = error,
        }
    }

    fn load_folder(&mut self, folder: Object, reset_stack: bool) {
        if folder.classname != "DBFolder" {
            self.status = format!(
                "Home/selected object {} is {}, not a folder.",
                folder.id, folder.classname
            );
            return;
        }
        let result = match self.api.as_ref() {
            Some(api) => api.get_children(&folder.id),
            None => Err("No authenticated API client is available.".to_string()),
        };
        match result {
            Ok(children) => {
                let (index_text, index_error) = self.fetch_folder_index(&folder.id);
                if reset_stack {
                    self.folder_stack.clear();
                }
                self.folder_stack.push(folder.clone());
                self.folder_children = children;
                self.folder_selected = 0;
                self.folder_index_text = index_text;
                self.folder_index_scroll = 0;
                self.details = None;
                self.details_text = None;
                self.screen = Screen::Folder;
                self.status = match index_error {
                    Some(error) => {
                        format!(
                            "Opened folder: {}. Could not load index content: {error}",
                            folder.name
                        )
                    }
                    None => format!("Opened folder: {}", folder.name),
                };
            }
            Err(error) => self.status = error,
        }
    }

    fn fetch_folder_index(&self, folder_id: &str) -> (Option<Text<'static>>, Option<String>) {
        let result = match self.api.as_ref() {
            Some(api) => api.get_folder_indexes(folder_id),
            None => Err("No authenticated API client is available.".to_string()),
        };
        match result {
            Ok(indexes) => match choose_index(indexes, &self.language) {
                Some(index) => {
                    let (text, error) = rendered_object_content(&index);
                    (Some(text), error)
                }
                None => (None, None),
            },
            Err(error) => (None, Some(error)),
        }
    }

    fn go_to_parent_folder(&mut self) {
        if self.folder_stack.len() <= 1 {
            self.folder_stack.clear();
            self.folder_children.clear();
            self.folder_selected = 0;
            self.screen = Screen::Search;
            self.status = "Returned to search results.".to_string();
            return;
        }

        let parent = self.folder_stack[self.folder_stack.len() - 2].clone();
        let result = match self.api.as_ref() {
            Some(api) => api.get_children(&parent.id),
            None => Err("No authenticated API client is available.".to_string()),
        };
        match result {
            Ok(children) => {
                self.folder_stack.pop();
                self.folder_children = children;
                self.folder_selected = 0;
                let (index_text, index_error) = self.fetch_folder_index(&parent.id);
                self.folder_index_text = index_text;
                self.folder_index_scroll = 0;
                self.status = match index_error {
                    Some(error) => {
                        format!(
                            "Returned to folder: {}. Could not load index content: {error}",
                            parent.name
                        )
                    }
                    None => format!("Returned to folder: {}", parent.name),
                };
            }
            Err(error) => self.status = error,
        }
    }

    fn open_selected_details(&mut self, return_to: Screen) {
        let object = match return_to {
            Screen::Search => self.search_results.get(self.search_selected),
            Screen::Folder => self.folder_children.get(self.folder_selected),
            _ => None,
        };
        let Some(object_id) = object.map(|object| object.id.clone()) else {
            self.status = "Select an object first.".to_string();
            return;
        };
        let result = match self.api.as_ref() {
            Some(api) => api.get_object(&object_id),
            None => Err("No authenticated API client is available.".to_string()),
        };
        match result {
            Ok(object) => {
                let (content, render_error) = rendered_object_content(&object);
                self.status = format!("Loaded details for {}.", object.name);
                self.details = Some(object);
                self.details_text = Some(content);
                if let Some(error) = render_error {
                    self.status = format!("Could not render object content: {error}");
                }
                self.detail_return = return_to;
                self.detail_scroll = 0;
                self.screen = Screen::Details;
            }
            Err(error) => self.status = error,
        }
    }
}

fn draw_object_list(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    objects: &[Object],
    selected: usize,
) {
    let items: Vec<ListItem> = objects
        .iter()
        .map(|object| {
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{:<30}", object.name),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::raw(format!("{:<14}", object.classname)),
                Span::styled(&object.id, Style::default().fg(Color::DarkGray)),
            ]))
        })
        .collect();
    let list = List::new(items)
        .highlight_style(
            Style::default()
                .bg(Color::Blue)
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("› ");
    let mut state = ListState::default();
    if !objects.is_empty() {
        state.select(Some(selected.min(objects.len() - 1)));
    }
    frame.render_stateful_widget(
        list.block(Block::default().title(title).borders(Borders::ALL)),
        area,
        &mut state,
    );
}

fn display_value(value: &Value) -> String {
    match value {
        Value::String(value) => value.clone(),
        _ => value.to_string(),
    }
}

fn centered_rect(width_percent: u16, height_percent: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - height_percent) / 2),
            Constraint::Percentage(height_percent),
            Constraint::Percentage((100 - height_percent) / 2),
        ])
        .split(area);
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - width_percent) / 2),
            Constraint::Percentage(width_percent),
            Constraint::Percentage((100 - width_percent) / 2),
        ])
        .split(vertical[1])[1]
}

fn rendered_object_content(object: &Object) -> (Text<'static>, Option<String>) {
    let is_page = matches!(object.classname.as_str(), "DBPage" | "DBNews");
    let is_note = object.classname == "DBNote";
    let mut lines = Vec::new();
    let mut render_error = None;

    if is_page || is_note {
        lines.push(Line::from(Span::styled(
            object.name.clone(),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )));
        lines.push(Line::default());
        append_multiline(&mut lines, &object.description);

        if is_page {
            let html = object
                .fields
                .get("html")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if !html.is_empty() {
                let (html_text, error) = html_to_text(html, 100);
                lines.extend(html_text.lines);
                render_error = error;
            }
        }
    } else {
        lines.push(Line::from(format!("ID: {}", object.id)));
        lines.push(Line::from(format!("Type: {}", object.classname)));
        lines.push(Line::from(format!("Name: {}", object.name)));
        if !object.father_id.is_empty() {
            lines.push(Line::from(format!("Parent ID: {}", object.father_id)));
        }
        if !object.description.is_empty() {
            lines.push(Line::default());
            append_multiline(&mut lines, &object.description);
        }
        for (key, value) in &object.fields {
            lines.push(Line::from(format!("{key}: {}", display_value(value))));
        }
    }

    (Text::from(lines), render_error)
}

fn append_multiline(lines: &mut Vec<Line<'static>>, text: &str) {
    lines.extend(text.lines().map(|line| Line::from(line.to_string())));
}

fn html_to_text(html: &str, width: usize) -> (Text<'static>, Option<String>) {
    let rendered = html2text::from_read_rich(html.as_bytes(), width);
    match rendered {
        Ok(lines) => {
            let lines = lines
                .into_iter()
                .map(|line| {
                    let plain = line
                        .tagged_strings()
                        .map(|segment| segment.s.as_str())
                        .collect::<String>();
                    let heading_prefix = markdown_heading_prefix_len(&plain);
                    let mut byte_offset = 0;
                    let spans = line
                        .tagged_strings()
                        .filter_map(|segment| {
                            let segment_start = byte_offset;
                            byte_offset += segment.s.len();
                            let skip = heading_prefix
                                .unwrap_or_default()
                                .saturating_sub(segment_start)
                                .min(segment.s.len());
                            if skip == segment.s.len() {
                                return None;
                            }
                            let mut style = rich_annotation_style(&segment.tag);
                            if heading_prefix.is_some() {
                                style = style.fg(Color::Cyan).add_modifier(Modifier::BOLD);
                            }
                            Some(Span::styled(segment.s[skip..].to_string(), style))
                        })
                        .collect::<Vec<_>>();
                    Line::from(spans)
                })
                .collect::<Vec<_>>();
            (Text::from(lines), None)
        }
        Err(error) => {
            let message = format!("Could not render HTML content: {error}");
            (Text::from(message.clone()), Some(message))
        }
    }
}

fn markdown_heading_prefix_len(line: &str) -> Option<usize> {
    let hashes = line.bytes().take_while(|byte| *byte == b'#').count();
    if (1..=6).contains(&hashes) && line.as_bytes().get(hashes) == Some(&b' ') {
        Some(hashes + 1)
    } else {
        None
    }
}

fn rich_annotation_style(annotations: &[RichAnnotation]) -> Style {
    let mut style = Style::default();
    for annotation in annotations {
        style = match annotation {
            RichAnnotation::Link(_) => style.fg(Color::Blue).add_modifier(Modifier::UNDERLINED),
            RichAnnotation::Image(_) => style.fg(Color::Yellow),
            RichAnnotation::Emphasis => style.add_modifier(Modifier::ITALIC),
            RichAnnotation::Strong => style.add_modifier(Modifier::BOLD),
            RichAnnotation::Strikeout => style.add_modifier(Modifier::CROSSED_OUT),
            RichAnnotation::Code | RichAnnotation::Preformat(_) => style.fg(Color::Yellow),
            RichAnnotation::Default
            | RichAnnotation::Colour(_)
            | RichAnnotation::BgColour(_)
            | _ => style,
        };
    }
    style
}

fn choose_index(indexes: Vec<Object>, language: &str) -> Option<Object> {
    let requested = normalize_language(language);
    if let Some(exact_match) = indexes
        .iter()
        .find(|index| normalize_language(&index.language) == requested)
    {
        return Some(exact_match.clone());
    }

    let requested_base = requested.split('_').next().unwrap_or_default();
    let base_matches: Vec<_> = indexes
        .iter()
        .filter(|index| {
            normalize_language(&index.language)
                .split('_')
                .next()
                .unwrap_or_default()
                == requested_base
        })
        .collect();
    if base_matches.len() == 1 {
        return Some(base_matches[0].clone());
    }

    indexes.into_iter().next()
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::{TcpListener, TcpStream},
        thread,
    };

    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use ratatui::style::Modifier;

    use super::{choose_index, rendered_object_content, App, Object, Screen};

    fn read_request(stream: &TcpStream) -> String {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut request = String::new();
        let mut content_length = 0;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line == "\r\n" {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                if name.eq_ignore_ascii_case("content-length") {
                    content_length = value.trim().parse().unwrap();
                }
            }
            request.push_str(&line);
        }
        let mut body = vec![0; content_length];
        reader.read_exact(&mut body).unwrap();
        request.push_str(&String::from_utf8(body).unwrap());
        request
    }

    fn respond(mut stream: TcpStream, body: &str) {
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        )
        .unwrap();
    }

    #[test]
    fn login_loads_home_details_without_searching() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            assert!(read_request(&stream).starts_with("POST /login HTTP/1.1"));
            respond(stream, r#"{"access_token":"test-token"}"#);

            let (stream, _) = listener.accept().unwrap();
            let home_request = read_request(&stream);
            assert!(home_request.starts_with("GET /content/-10 HTTP/1.1"));
            assert!(home_request
                .to_ascii_lowercase()
                .contains("authorization: bearer test-token"));
            respond(
                stream,
                r#"{"data":{"id":"-10","name":"Home","description":"Welcome"},"metadata":{"classname":"DBPage"}}"#,
            );
        });

        let mut app = App::new(
            format!("http://{address}"),
            "-10".to_string(),
            "en_us".to_string(),
        );
        app.username = "tester".to_string();
        app.password = "secret".to_string();
        app.login();
        server.join().unwrap();

        assert!(matches!(app.screen, Screen::Details));
        assert_eq!(app.details.as_ref().unwrap().name, "Home");
        assert_eq!(app.status, "Loaded home object: Home");
    }

    #[test]
    fn folder_home_loads_language_index_and_children_after_login() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            assert!(read_request(&stream).starts_with("POST /login HTTP/1.1"));
            respond(stream, r#"{"access_token":"test-token"}"#);

            let (stream, _) = listener.accept().unwrap();
            assert!(read_request(&stream).starts_with("GET /content/-10 HTTP/1.1"));
            respond(
                stream,
                r#"{"data":{"id":"-10","name":"Home","description":"Fallback"},"metadata":{"classname":"DBFolder"}}"#,
            );

            let (stream, _) = listener.accept().unwrap();
            assert!(read_request(&stream).starts_with("GET /nav/children/-10 HTTP/1.1"));
            respond(
                stream,
                r#"{"children":[{"data":{"id":"child-1","name":"Child"},"metadata":{"classname":"DBFolder"}}],"count":1}"#,
            );

            let (stream, _) = listener.accept().unwrap();
            assert!(read_request(&stream).starts_with("GET /nav/-10/indexes HTTP/1.1"));
            respond(
                stream,
                r#"{"indexes":[{"data":{"id":"index-us","name":"index","language":"en_us","description":"Index description","html":"<h1>Welcome</h1><p>Home content.</p>"},"metadata":{"classname":"DBPage"}}],"count":1}"#,
            );
        });

        let mut app = App::new(
            format!("http://{address}"),
            "-10".to_string(),
            "en_us".to_string(),
        );
        app.username = "tester".to_string();
        app.password = "secret".to_string();
        app.login();
        server.join().unwrap();

        assert!(matches!(app.screen, Screen::Folder));
        assert_eq!(app.folder_children[0].id, "child-1");
        let index_content = app.folder_index_text.as_ref().unwrap().to_string();
        assert!(index_content.contains("index"));
        assert!(index_content.contains("Index description"));
        assert!(index_content.contains("Welcome"));
        assert!(index_content.contains("Home content."));
    }

    #[test]
    fn arrow_keys_open_folder_show_content_and_return_to_parent() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            assert!(read_request(&stream).starts_with("POST /login HTTP/1.1"));
            respond(stream, r#"{"access_token":"test-token"}"#);

            let (stream, _) = listener.accept().unwrap();
            assert!(read_request(&stream).starts_with("GET /content/-10 HTTP/1.1"));
            respond(
                stream,
                r#"{"data":{"id":"-10","name":"Home"},"metadata":{"classname":"DBFolder"}}"#,
            );

            let (stream, _) = listener.accept().unwrap();
            assert!(read_request(&stream).starts_with("GET /nav/children/-10 HTTP/1.1"));
            respond(
                stream,
                r#"{"children":[{"data":{"id":"child-1","name":"Child"},"metadata":{"classname":"DBFolder"}},{"data":{"id":"page-1","name":"Page"},"metadata":{"classname":"DBPage"}}],"count":2}"#,
            );
            let (stream, _) = listener.accept().unwrap();
            assert!(read_request(&stream).starts_with("GET /nav/-10/indexes HTTP/1.1"));
            respond(stream, r#"{"indexes":[],"count":0}"#);

            let (stream, _) = listener.accept().unwrap();
            assert!(read_request(&stream).starts_with("GET /nav/children/child-1 HTTP/1.1"));
            respond(stream, r#"{"children":[],"count":0}"#);
            let (stream, _) = listener.accept().unwrap();
            assert!(read_request(&stream).starts_with("GET /nav/child-1/indexes HTTP/1.1"));
            respond(stream, r#"{"indexes":[],"count":0}"#);

            let (stream, _) = listener.accept().unwrap();
            assert!(read_request(&stream).starts_with("GET /nav/children/-10 HTTP/1.1"));
            respond(
                stream,
                r#"{"children":[{"data":{"id":"child-1","name":"Child"},"metadata":{"classname":"DBFolder"}},{"data":{"id":"page-1","name":"Page"},"metadata":{"classname":"DBPage"}}],"count":2}"#,
            );
            let (stream, _) = listener.accept().unwrap();
            assert!(read_request(&stream).starts_with("GET /nav/-10/indexes HTTP/1.1"));
            respond(stream, r#"{"indexes":[],"count":0}"#);

            let (stream, _) = listener.accept().unwrap();
            assert!(read_request(&stream).starts_with("GET /content/page-1 HTTP/1.1"));
            respond(
                stream,
                r#"{"data":{"id":"page-1","name":"Page","html":"<p>Text</p>"},"metadata":{"classname":"DBPage"}}"#,
            );
        });

        let mut app = App::new(
            format!("http://{address}"),
            "-10".to_string(),
            "en_us".to_string(),
        );
        app.username = "tester".to_string();
        app.password = "secret".to_string();
        app.login();

        app.handle_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert!(matches!(app.screen, Screen::Folder));
        assert_eq!(app.folder_stack.len(), 2);

        app.handle_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
        assert!(matches!(app.screen, Screen::Folder));
        assert_eq!(app.folder_stack.len(), 1);

        app.folder_selected = 1;
        app.handle_key(KeyEvent::new(KeyCode::Right, KeyModifiers::NONE));
        assert!(matches!(app.screen, Screen::Details));
        assert_eq!(app.details.as_ref().unwrap().id, "page-1");

        app.handle_key(KeyEvent::new(KeyCode::Left, KeyModifiers::NONE));
        assert!(matches!(app.screen, Screen::Folder));

        server.join().unwrap();
    }

    #[test]
    fn chooses_folder_index_for_configured_language() {
        let indexes = vec![
            Object {
                id: "english-gb".to_string(),
                language: "en_gb".to_string(),
                ..Object::default()
            },
            Object {
                id: "english-us".to_string(),
                language: "en_us".to_string(),
                ..Object::default()
            },
            Object {
                id: "italian".to_string(),
                language: "it_it".to_string(),
                ..Object::default()
            },
        ];

        assert_eq!(
            choose_index(indexes.clone(), "en_us").unwrap().id,
            "english-us"
        );
        assert_eq!(choose_index(indexes, "fr_fr").unwrap().id, "english-gb");
    }

    #[test]
    fn page_content_renders_html_emphasis_without_markdown_markers() {
        let page = Object {
            id: "page-1".to_string(),
            name: "A title".to_string(),
            classname: "DBPage".to_string(),
            description: "First description line\nSecond description line".to_string(),
            fields: [(
                "html".to_string(),
                serde_json::Value::String(
                    "<h2>Section title</h2><p><strong>Bold text</strong> and <em>emphasis</em></p>"
                        .to_string(),
                ),
            )]
            .into_iter()
            .collect(),
            ..Object::default()
        };
        let (content, error) = rendered_object_content(&page);
        let plain = content.to_string();

        assert!(error.is_none());
        assert!(plain.contains("A title"));
        assert!(plain.contains("First description line"));
        assert!(plain.contains("Second description line"));
        assert!(plain.contains("Section title"));
        assert!(plain.contains("Bold text"));
        assert!(!plain.contains("##"), "{plain:?}");
        assert!(!plain.contains("**"), "{plain:?}");
        let title_span = content
            .lines
            .iter()
            .flat_map(|line| &line.spans)
            .find(|span| span.content == "A title")
            .unwrap();
        assert!(title_span.style.add_modifier.contains(Modifier::BOLD));
        let bold_span = content
            .lines
            .iter()
            .flat_map(|line| &line.spans)
            .find(|span| span.content == "Bold text")
            .unwrap();
        assert!(bold_span.style.add_modifier.contains(Modifier::BOLD));
    }

    #[test]
    fn note_content_uses_title_and_multiline_description() {
        let note = Object {
            classname: "DBNote".to_string(),
            name: "Note title".to_string(),
            description: "First line\nSecond line".to_string(),
            ..Object::default()
        };
        let (content, error) = rendered_object_content(&note);
        let plain = content.to_string();

        assert!(error.is_none());
        assert!(plain.contains("Note title"));
        assert!(plain.contains("First line\nSecond line"));
    }
}
