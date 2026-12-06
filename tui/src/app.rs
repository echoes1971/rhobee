use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::{
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
    Frame,
};

use crate::api::{ApiClient, Object};

enum Screen {
    Login,
    Search,
}

pub struct App {
    screen: Screen,
    api: Option<ApiClient>,
    base_url: String,
    username: String,
    password: String,
    login_focus: usize,
    query: String,
    editing_query: bool,
    objects: Vec<Object>,
    selected: usize,
    status: String,
}

impl App {
    pub fn new(base_url: String) -> Self {
        Self {
            screen: Screen::Login,
            api: None,
            base_url,
            username: String::new(),
            password: String::new(),
            login_focus: 0,
            query: String::new(),
            editing_query: false,
            objects: Vec::new(),
            selected: 0,
            status: "Enter the API base URL, then log in.".to_string(),
        }
    }

    pub fn draw(&mut self, frame: &mut Frame) {
        match self.screen {
            Screen::Login => self.draw_login(frame),
            Screen::Search => self.draw_search(frame),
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

    fn login_field(
        &self,
        frame: &mut Frame,
        area: ratatui::layout::Rect,
        index: usize,
        label: &str,
        value: &str,
    ) {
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
            Paragraph::new("ρBee TUI · Object search  |  / search  ↑↓ select  r refresh  q quit")
                .block(Block::default().borders(Borders::ALL)),
            rows[0],
        );

        let query_label = if self.editing_query {
            "Search (Enter runs, Esc cancels)"
        } else {
            "Search (press / to edit)"
        };
        frame.render_widget(
            Paragraph::new(self.query.as_str())
                .style(if self.editing_query {
                    Style::default().fg(Color::Yellow)
                } else {
                    Style::default()
                })
                .block(Block::default().title(query_label).borders(Borders::ALL)),
            rows[1],
        );

        let items: Vec<ListItem> = self
            .objects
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
        if !self.objects.is_empty() {
            state.select(Some(self.selected.min(self.objects.len() - 1)));
        }
        frame.render_stateful_widget(
            list.block(
                Block::default()
                    .title(format!(" Results ({}) ", self.objects.len()))
                    .borders(Borders::ALL),
            ),
            rows[2],
            &mut state,
        );
        frame.render_widget(Paragraph::new(self.status.as_str()), rows[3]);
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
                self.search();
            }
            Err(error) => self.status = error,
        }
    }

    fn handle_search_key(&mut self, key: KeyEvent) -> bool {
        if self.editing_query {
            match key.code {
                KeyCode::Enter => {
                    self.editing_query = false;
                    self.search();
                }
                KeyCode::Esc => self.editing_query = false,
                KeyCode::Backspace => {
                    self.query.pop();
                }
                KeyCode::Char(character) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                    self.query.push(character);
                }
                _ => {}
            }
            return false;
        }

        match key.code {
            KeyCode::Char('q') => return true,
            KeyCode::Char('/') => self.editing_query = true,
            KeyCode::Char('r') => self.search(),
            KeyCode::Down => {
                if !self.objects.is_empty() {
                    self.selected = (self.selected + 1).min(self.objects.len() - 1);
                }
            }
            KeyCode::Up => self.selected = self.selected.saturating_sub(1),
            KeyCode::Enter => {
                if let Some(object) = self.objects.get(self.selected) {
                    self.status = format!("{} · {} · {}", object.name, object.classname, object.id);
                }
            }
            _ => {}
        }
        false
    }

    fn search(&mut self) {
        let Some(api) = self.api.as_ref() else {
            self.status = "No authenticated API client is available.".to_string();
            return;
        };
        let result = api.search_objects(&self.query);
        match result {
            Ok(objects) => {
                self.selected = 0;
                self.status = format!("Loaded {} objects.", objects.len());
                self.objects = objects;
            }
            Err(error) => self.status = error,
        }
    }
}

fn centered_rect(
    width_percent: u16,
    height_percent: u16,
    area: ratatui::layout::Rect,
) -> ratatui::layout::Rect {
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
