//! A single-row integer slider with a fixed-width value readout.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use ratatui::{buffer::Buffer, layout::Rect, style::Style};
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Debug)]
pub struct Model {
    min: i32,
    max: i32,
    value: i32,
    step: i32,
    pub suffix: String,
    pub filled_style: Style,
    pub track_style: Style,
    pub thumb_style: Style,
    pub value_style: Style,
}

impl Model {
    /// Create a slider over an inclusive range. The initial value is clamped.
    pub fn new(min: i32, max: i32, value: i32) -> Self {
        assert!(min <= max, "slider minimum exceeds maximum");
        Self {
            min,
            max,
            value: value.clamp(min, max),
            step: 1,
            suffix: String::new(),
            filled_style: Style::default(),
            track_style: Style::default(),
            thumb_style: Style::default(),
            value_style: Style::default(),
        }
    }

    pub fn value(&self) -> i32 {
        self.value
    }

    pub fn set_value(&mut self, value: i32) {
        self.value = value.clamp(self.min, self.max);
    }

    pub fn set_step(&mut self, step: i32) {
        self.step = step.max(1);
    }

    /// Returns whether this slider consumed the key, even at a limit.
    pub fn handle_key(&mut self, key: &KeyEvent) -> bool {
        if key.kind == KeyEventKind::Release {
            return false;
        }
        self.set_value(match key.code {
            KeyCode::Left | KeyCode::Down => self.value.saturating_sub(self.step),
            KeyCode::Right | KeyCode::Up => self.value.saturating_add(self.step),
            KeyCode::Home => self.min,
            KeyCode::End => self.max,
            _ => return false,
        });
        true
    }

    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return;
        }
        let width = usize::from(area.width);
        let digits = self.min.to_string().len().max(self.max.to_string().len());
        let label = format!("{:>digits$}{}", self.value, self.suffix);
        let track = width.saturating_sub(label.width() + 1);
        const THUMB: &str = "⚪";
        if track < THUMB.width() {
            let compact = format!("{}{}", self.value, self.suffix);
            buf.set_stringn(
                area.x,
                area.y,
                format!("{compact:<width$}"),
                width,
                self.value_style,
            );
            return;
        }
        let span = i64::from(self.max) - i64::from(self.min);
        let offset = i64::from(self.value) - i64::from(self.min);
        let travel = track - THUMB.width();
        let thumb = ((offset * travel as i64 + span / 2) / span.max(1)) as u16;
        let x = area.x + thumb;
        for col in area.x..x {
            buf[(col, area.y)].set_char('━').set_style(self.filled_style);
        }
        buf.set_string(x, area.y, THUMB, self.thumb_style);
        let after = x + THUMB.width() as u16;
        for col in after..area.x + track as u16 {
            buf[(col, area.y)].set_char('─').set_style(self.track_style);
        }
        buf.set_string(
            area.x + track as u16,
            area.y,
            format!(" {label}"),
            self.value_style,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_clamp_at_both_ends() {
        let mut slider = Model::new(-10, 10, 99);
        slider.set_step(6);
        for (code, value) in [
            (KeyCode::Right, 10),
            (KeyCode::Down, 4),
            (KeyCode::Home, -10),
            (KeyCode::Left, -10),
            (KeyCode::Up, -4),
            (KeyCode::End, 10),
        ] {
            assert!(slider.handle_key(&code.into()));
            assert_eq!(slider.value(), value);
        }
        assert!(!slider.handle_key(&KeyCode::Tab.into()));
    }

    #[test]
    fn readout_stays_aligned_as_thumb_moves() {
        let mut slider = Model::new(0, 100, 0);
        slider.suffix = "%".into();
        let mut buf = Buffer::empty(Rect::new(0, 0, 10, 1));
        for (value, line) in [(0, "⚪───   0%"), (50, "━━⚪─  50%"), (100, "━━━⚪ 100%")]
        {
            slider.set_value(value);
            slider.render(buf.area, &mut buf);
            assert_eq!(buf, Buffer::with_lines([line]));
        }
    }

    #[test]
    fn narrow_area_preserves_neighbours() {
        let mut buf = Buffer::with_lines(["........"]);
        Model::new(7, 7, 7).render(Rect::new(2, 0, 1, 1), &mut buf);
        assert_eq!(buf, Buffer::with_lines(["..7....."]));
    }
}
