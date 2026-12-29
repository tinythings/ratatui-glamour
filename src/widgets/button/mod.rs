//! A single-line button. The caller owns focus and dispatches activation.
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use ratatui::{buffer::Buffer, layout::Rect, style::Style, text::Line, widgets::Widget};
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Debug)]
pub struct Model {
    pub label: String,
    pub style: Style,
    pub focused_style: Style,
    pub focused: bool,
}

impl Model {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            style: Style::default(),
            focused_style: Style::default().add_modifier(ratatui::style::Modifier::REVERSED),
            focused: false,
        }
    }

    /// Width with one space on each side. Larger areas center the label.
    pub fn width(&self) -> u16 {
        u16::try_from(self.label.width())
            .unwrap_or(u16::MAX)
            .saturating_add(2)
    }

    pub fn handle_key(&self, key: &KeyEvent) -> bool {
        self.focused
            && key.kind == KeyEventKind::Press
            && matches!(key.code, KeyCode::Enter | KeyCode::Char(' '))
    }

    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        let area = Rect::new(area.x, area.y, area.width, area.height.min(1)).intersection(buf.area);
        if area.is_empty() {
            return;
        }
        let style = if self.focused {
            self.focused_style
        } else {
            self.style
        };
        for x in area.x..area.right() {
            buf[(x, area.y)].set_char(' ').set_style(style);
        }
        Line::from(self.label.as_str())
            .centered()
            .style(style)
            .render(area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_in_assigned_cells_and_activates_only_on_focus() {
        let mut b = Model::new("OK");
        let mut buf = Buffer::with_lines([".........."]);
        b.render(Rect::new(1, 0, 8, 1), &mut buf);
        assert_eq!(buf, Buffer::with_lines([".   OK   ."]));
        assert_eq!(b.width(), 4);
        assert!(!b.handle_key(&KeyCode::Enter.into()));
        b.focused = true;
        assert!(b.handle_key(&KeyCode::Enter.into()));
        assert!(!b.handle_key(&KeyCode::Left.into()));
    }
}
