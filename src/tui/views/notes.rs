//! Session Notes (journal) view.
//!
//! Displays notes for the current session/campaign with full CRUD,
//! category filtering, search, and pinning. Backed by `SessionManager`.

use crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState},
    Frame,
};

use crate::core::session::notes::{NoteCategory, SessionNote};
use crate::tui::services::Services;
use crate::tui::theme;
use crate::tui::widgets::input_buffer::InputBuffer;

// ============================================================================
// Notes View State
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq)]
enum NotesMode {
    /// Browsing the list of notes.
    List,
    /// Viewing a single note's detail.
    Detail,
    /// Composing a new note.
    Compose,
    /// Searching notes.
    Search,
}

pub struct NotesViewState {
    mode: NotesMode,
    notes: Vec<SessionNote>,
    selected: usize,
    detail_scroll: u16,
    filter_category: Option<NoteCategory>,
    search_buf: InputBuffer,
    compose_title: InputBuffer,
    compose_body: InputBuffer,
    compose_field: ComposeField,
    loaded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum ComposeField {
    Title,
    Body,
}

impl NotesViewState {
    pub fn new() -> Self {
        Self {
            mode: NotesMode::List,
            notes: Vec::new(),
            selected: 0,
            detail_scroll: 0,
            filter_category: None,
            search_buf: InputBuffer::new(),
            compose_title: InputBuffer::new(),
            compose_body: InputBuffer::new(),
            compose_field: ComposeField::Title,
            loaded: false,
        }
    }

    pub fn load(&mut self, services: &Services) {
        let session = services.session.clone();
        // Load all notes (no session filter — shows all notes)
        self.notes = session.search_notes("", None);
        self.notes.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        self.loaded = true;
        if self.selected >= self.notes.len() {
            self.selected = self.notes.len().saturating_sub(1);
        }
    }

    pub fn handle_input(&mut self, event: &Event, services: &Services) -> bool {
        let Event::Key(KeyEvent {
            code,
            modifiers,
            kind: KeyEventKind::Press,
            ..
        }) = event
        else {
            return false;
        };

        match self.mode {
            NotesMode::List => self.handle_list_input(*code, *modifiers, services),
            NotesMode::Detail => self.handle_detail_input(*code),
            NotesMode::Compose => self.handle_compose_input(*code, *modifiers, services),
            NotesMode::Search => self.handle_search_input(*code, *modifiers, services),
        }
    }

    fn handle_list_input(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        services: &Services,
    ) -> bool {
        match (modifiers, code) {
            (KeyModifiers::NONE, KeyCode::Char('j')) | (KeyModifiers::NONE, KeyCode::Down) => {
                if !self.notes.is_empty() {
                    self.selected = (self.selected + 1).min(self.notes.len() - 1);
                }
                true
            }
            (KeyModifiers::NONE, KeyCode::Char('k')) | (KeyModifiers::NONE, KeyCode::Up) => {
                self.selected = self.selected.saturating_sub(1);
                true
            }
            (KeyModifiers::NONE, KeyCode::Enter) => {
                if !self.notes.is_empty() {
                    self.mode = NotesMode::Detail;
                    self.detail_scroll = 0;
                }
                true
            }
            (KeyModifiers::NONE, KeyCode::Char('n')) => {
                self.mode = NotesMode::Compose;
                self.compose_title.clear();
                self.compose_body.clear();
                self.compose_field = ComposeField::Title;
                true
            }
            (KeyModifiers::NONE, KeyCode::Char('/')) => {
                self.mode = NotesMode::Search;
                self.search_buf.clear();
                true
            }
            (KeyModifiers::NONE, KeyCode::Char('p')) => {
                // Toggle pin on selected note
                if let Some(note) = self.notes.get(self.selected).cloned() {
                    let mut updated = note;
                    updated.is_pinned = !updated.is_pinned;
                    let _ = services.session.update_note(updated);
                    self.load(services);
                }
                true
            }
            (KeyModifiers::NONE, KeyCode::Char('d')) => {
                // Delete selected note
                if let Some(note) = self.notes.get(self.selected) {
                    let _ = services.session.delete_note(&note.id);
                    self.load(services);
                }
                true
            }
            (KeyModifiers::NONE, KeyCode::Char('c')) => {
                // Cycle category filter
                self.filter_category = match &self.filter_category {
                    None => Some(NoteCategory::General),
                    Some(NoteCategory::General) => Some(NoteCategory::Combat),
                    Some(NoteCategory::Combat) => Some(NoteCategory::Character),
                    Some(NoteCategory::Character) => Some(NoteCategory::Plot),
                    Some(NoteCategory::Plot) => Some(NoteCategory::Quest),
                    Some(NoteCategory::Quest) => Some(NoteCategory::Loot),
                    Some(NoteCategory::Loot) => Some(NoteCategory::Location),
                    Some(NoteCategory::Location) => None,
                    Some(_) => None,
                };
                true
            }
            _ => false,
        }
    }

    fn handle_detail_input(&mut self, code: KeyCode) -> bool {
        match code {
            KeyCode::Esc | KeyCode::Char('q') => {
                self.mode = NotesMode::List;
                true
            }
            KeyCode::Char('j') | KeyCode::Down => {
                self.detail_scroll = self.detail_scroll.saturating_add(1);
                true
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.detail_scroll = self.detail_scroll.saturating_sub(1);
                true
            }
            _ => false,
        }
    }

    fn handle_compose_input(
        &mut self,
        code: KeyCode,
        modifiers: KeyModifiers,
        services: &Services,
    ) -> bool {
        match (modifiers, code) {
            (KeyModifiers::NONE, KeyCode::Esc) => {
                self.mode = NotesMode::List;
                true
            }
            (KeyModifiers::NONE, KeyCode::Tab) => {
                self.compose_field = match self.compose_field {
                    ComposeField::Title => ComposeField::Body,
                    ComposeField::Body => ComposeField::Title,
                };
                true
            }
            (KeyModifiers::CONTROL, KeyCode::Char('s')) => {
                // Save the note
                let title = self.compose_title.text().to_string();
                let body = self.compose_body.text().to_string();
                if !title.is_empty() {
                    let note = SessionNote::new("default", "default", title, body);
                    let _ = services.session.create_note(note);
                    self.load(services);
                    self.mode = NotesMode::List;
                }
                true
            }
            _ => {
                let buf = match self.compose_field {
                    ComposeField::Title => &mut self.compose_title,
                    ComposeField::Body => &mut self.compose_body,
                };
                match code {
                    KeyCode::Char(c) => {
                        buf.insert_char(c);
                        true
                    }
                    KeyCode::Backspace => {
                        buf.backspace();
                        true
                    }
                    KeyCode::Left => {
                        buf.move_left();
                        true
                    }
                    KeyCode::Right => {
                        buf.move_right();
                        true
                    }
                    _ => false,
                }
            }
        }
    }

    fn handle_search_input(
        &mut self,
        code: KeyCode,
        _modifiers: KeyModifiers,
        services: &Services,
    ) -> bool {
        match code {
            KeyCode::Esc => {
                self.mode = NotesMode::List;
                self.load(services);
                true
            }
            KeyCode::Enter => {
                let query = self.search_buf.text().to_string();
                self.notes = services.session.search_notes(&query, None);
                self.notes.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
                self.selected = 0;
                self.mode = NotesMode::List;
                true
            }
            KeyCode::Char(c) => {
                self.search_buf.insert_char(c);
                true
            }
            KeyCode::Backspace => {
                self.search_buf.backspace();
                true
            }
            _ => false,
        }
    }

    #[allow(dead_code)]
    pub fn poll(&mut self) {
        // No async polling needed for notes
    }

    // ========================================================================
    // Rendering
    // ========================================================================

    pub fn render(&self, frame: &mut Frame, area: Rect) {
        match self.mode {
            NotesMode::List | NotesMode::Search => self.render_list(frame, area),
            NotesMode::Detail => self.render_detail(frame, area),
            NotesMode::Compose => self.render_compose(frame, area),
        }
    }

    fn render_list(&self, frame: &mut Frame, area: Rect) {
        let filter_label = match &self.filter_category {
            Some(cat) => format!(" [{}] ", cat.display()),
            None => " All ".to_string(),
        };

        let title = format!(
            " Notes ({}{}) ",
            self.filtered_notes().len(),
            filter_label,
        );

        let block = Block::default()
            .title(title)
            .title_alignment(Alignment::Center)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme::PRIMARY));

        let inner = block.inner(area);
        frame.render_widget(block, area);

        if self.mode == NotesMode::Search {
            let chunks = Layout::vertical([Constraint::Length(1), Constraint::Min(1)])
                .split(inner);
            let search_line = Line::from(vec![
                Span::styled(" / ", Style::default().fg(theme::ACCENT)),
                Span::raw(self.search_buf.text()),
                Span::styled("_", Style::default().fg(theme::PRIMARY_LIGHT)),
            ]);
            frame.render_widget(Paragraph::new(search_line), chunks[0]);
            self.render_note_list(frame, chunks[1]);
            return;
        }

        // Hints bar + list
        let chunks = Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).split(inner);
        let hints = Line::from(vec![
            Span::styled(" n", Style::default().fg(theme::ACCENT)),
            Span::raw(":new "),
            Span::styled("/", Style::default().fg(theme::ACCENT)),
            Span::raw(":search "),
            Span::styled("p", Style::default().fg(theme::ACCENT)),
            Span::raw(":pin "),
            Span::styled("d", Style::default().fg(theme::ACCENT)),
            Span::raw(":delete "),
            Span::styled("c", Style::default().fg(theme::ACCENT)),
            Span::raw(":filter "),
            Span::styled("Enter", Style::default().fg(theme::ACCENT)),
            Span::raw(":open"),
        ]);
        frame.render_widget(Paragraph::new(hints), chunks[0]);
        self.render_note_list(frame, chunks[1]);
    }

    fn render_note_list(&self, frame: &mut Frame, area: Rect) {
        let filtered = self.filtered_notes();

        if filtered.is_empty() {
            let empty = Paragraph::new(Line::from(Span::styled(
                "No notes. Press 'n' to create one.",
                Style::default().fg(theme::TEXT_DIM),
            )))
            .alignment(Alignment::Center);
            frame.render_widget(empty, area);
            return;
        }

        let visible_height = area.height as usize;
        let start = (self.selected).saturating_sub(visible_height.saturating_sub(1));
        let end = (start + visible_height).min(filtered.len());

        let lines: Vec<Line> = filtered[start..end]
            .iter()
            .enumerate()
            .map(|(i, note)| {
                let idx = start + i;
                let is_selected = idx == self.selected;
                let pin = if note.is_pinned { "📌 " } else { "  " };
                let cat_icon = category_icon(&note.category);
                let title = if note.title.len() > 40 {
                    format!("{}...", &note.title[..37])
                } else {
                    note.title.clone()
                };
                let date = note.updated_at.format("%m/%d %H:%M").to_string();

                let style = if is_selected {
                    Style::default()
                        .fg(theme::ACCENT)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(theme::TEXT)
                };

                Line::from(vec![
                    Span::styled(
                        if is_selected { "▸ " } else { "  " },
                        Style::default().fg(theme::PRIMARY),
                    ),
                    Span::raw(pin),
                    Span::styled(cat_icon, Style::default().fg(theme::PRIMARY_LIGHT)),
                    Span::raw(" "),
                    Span::styled(title, style),
                    Span::styled(
                        format!("  {date}"),
                        Style::default().fg(theme::TEXT_MUTED),
                    ),
                ])
            })
            .collect();

        frame.render_widget(Paragraph::new(lines), area);

        // Scrollbar
        if filtered.len() > visible_height {
            let mut state =
                ScrollbarState::new(filtered.len()).position(self.selected);
            frame.render_stateful_widget(
                Scrollbar::new(ScrollbarOrientation::VerticalRight),
                area,
                &mut state,
            );
        }
    }

    fn render_detail(&self, frame: &mut Frame, area: Rect) {
        let Some(note) = self.notes.get(self.selected) else {
            self.render_list(frame, area);
            return;
        };

        let block = Block::default()
            .title(format!(" {} ", note.title))
            .title_alignment(Alignment::Center)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme::PRIMARY));

        let inner = block.inner(area);
        frame.render_widget(block, area);

        let mut lines = Vec::new();

        // Metadata header
        lines.push(Line::from(vec![
            Span::styled("Category: ", Style::default().fg(theme::TEXT_MUTED)),
            Span::styled(
                note.category.display(),
                Style::default().fg(theme::PRIMARY_LIGHT),
            ),
            Span::raw("  "),
            Span::styled("Created: ", Style::default().fg(theme::TEXT_MUTED)),
            Span::styled(
                note.created_at.format("%Y-%m-%d %H:%M").to_string(),
                Style::default().fg(theme::TEXT),
            ),
        ]));

        if !note.tags.is_empty() {
            lines.push(Line::from(vec![
                Span::styled("Tags: ", Style::default().fg(theme::TEXT_MUTED)),
                Span::styled(
                    note.tags.join(", "),
                    Style::default().fg(theme::ACCENT_SOFT),
                ),
            ]));
        }

        lines.push(Line::raw(""));
        lines.push(Line::from(Span::styled(
            "─".repeat(inner.width as usize),
            Style::default().fg(theme::TEXT_DIM),
        )));
        lines.push(Line::raw(""));

        // Content
        for line in note.content.lines() {
            lines.push(Line::from(Span::styled(
                line.to_string(),
                Style::default().fg(theme::TEXT),
            )));
        }

        // AI summary if present
        if let Some(ref summary) = note.ai_summary {
            lines.push(Line::raw(""));
            lines.push(Line::from(Span::styled(
                "AI Summary",
                Style::default()
                    .fg(theme::PRIMARY)
                    .add_modifier(Modifier::BOLD),
            )));
            lines.push(Line::from(Span::styled(
                summary.clone(),
                Style::default().fg(theme::TEXT_MUTED),
            )));
        }

        // Footer hints
        lines.push(Line::raw(""));
        lines.push(Line::from(vec![
            Span::styled(" Esc", Style::default().fg(theme::ACCENT)),
            Span::raw(":back "),
            Span::styled("j/k", Style::default().fg(theme::ACCENT)),
            Span::raw(":scroll"),
        ]));

        let para = Paragraph::new(lines).scroll((self.detail_scroll, 0));
        frame.render_widget(para, inner);
    }

    fn render_compose(&self, frame: &mut Frame, area: Rect) {
        let block = Block::default()
            .title(" New Note ")
            .title_alignment(Alignment::Center)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(theme::ACCENT));

        let inner = block.inner(area);
        frame.render_widget(block, area);

        let chunks = Layout::vertical([
            Constraint::Length(3), // Title
            Constraint::Min(3),   // Body
            Constraint::Length(1), // Hints
        ])
        .split(inner);

        // Title field
        let title_style = if self.compose_field == ComposeField::Title {
            Style::default().fg(theme::PRIMARY)
        } else {
            Style::default().fg(theme::TEXT_DIM)
        };
        let title_block = Block::default()
            .title(" Title ")
            .borders(Borders::ALL)
            .border_style(title_style);
        let title_inner = title_block.inner(chunks[0]);
        frame.render_widget(title_block, chunks[0]);
        let title_text = if self.compose_field == ComposeField::Title {
            format!("{}|", self.compose_title.text())
        } else {
            self.compose_title.text().to_string()
        };
        frame.render_widget(
            Paragraph::new(title_text).style(Style::default().fg(theme::TEXT)),
            title_inner,
        );

        // Body field
        let body_style = if self.compose_field == ComposeField::Body {
            Style::default().fg(theme::PRIMARY)
        } else {
            Style::default().fg(theme::TEXT_DIM)
        };
        let body_block = Block::default()
            .title(" Content ")
            .borders(Borders::ALL)
            .border_style(body_style);
        let body_inner = body_block.inner(chunks[1]);
        frame.render_widget(body_block, chunks[1]);
        let body_text = if self.compose_field == ComposeField::Body {
            format!("{}|", self.compose_body.text())
        } else {
            self.compose_body.text().to_string()
        };
        frame.render_widget(
            Paragraph::new(body_text).style(Style::default().fg(theme::TEXT)),
            body_inner,
        );

        // Hints
        let hints = Line::from(vec![
            Span::styled(" Ctrl+S", Style::default().fg(theme::ACCENT)),
            Span::raw(":save "),
            Span::styled("Tab", Style::default().fg(theme::ACCENT)),
            Span::raw(":switch field "),
            Span::styled("Esc", Style::default().fg(theme::ACCENT)),
            Span::raw(":cancel"),
        ]);
        frame.render_widget(Paragraph::new(hints), chunks[2]);
    }

    fn filtered_notes(&self) -> Vec<&SessionNote> {
        let notes: Vec<&SessionNote> = if let Some(ref cat) = self.filter_category {
            self.notes.iter().filter(|n| n.category == *cat).collect()
        } else {
            self.notes.iter().collect()
        };
        notes
    }
}

fn category_icon(cat: &NoteCategory) -> &'static str {
    match cat {
        NoteCategory::General => "📄",
        NoteCategory::Combat => "⚔",
        NoteCategory::Character => "👤",
        NoteCategory::Location => "📍",
        NoteCategory::Plot => "📖",
        NoteCategory::Quest => "🎯",
        NoteCategory::Loot => "📦",
        NoteCategory::Rules => "📕",
        NoteCategory::Meta => "⚙",
        NoteCategory::Worldbuilding => "🌍",
        NoteCategory::Dialogue => "💬",
        NoteCategory::Secret => "🔒",
        NoteCategory::Custom(_) => "📋",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_notes_initial_state() {
        let state = NotesViewState::new();
        assert_eq!(state.mode, NotesMode::List);
        assert!(state.notes.is_empty());
        assert!(!state.loaded);
    }

    #[test]
    fn test_notes_compose_field_toggle() {
        let mut state = NotesViewState::new();
        state.mode = NotesMode::Compose;
        assert_eq!(state.compose_field, ComposeField::Title);
        state.compose_field = match state.compose_field {
            ComposeField::Title => ComposeField::Body,
            ComposeField::Body => ComposeField::Title,
        };
        assert_eq!(state.compose_field, ComposeField::Body);
    }

    #[test]
    fn test_filtered_notes_all() {
        let state = NotesViewState::new();
        assert!(state.filtered_notes().is_empty());
    }
}
