//! Integer sliders with horizontal or vertical tracks and a value readout.
//!
//! ```
//! use ratatui::{buffer::Buffer, layout::Rect};
//! use ratatui_glamour::widgets::slider::Model;
//! let area = Rect::new(0, 0, 10, 20);
//! let mut buf = Buffer::empty(area);
//! let mut gain = Model::new(-12, 12, 0);
//! gain.vertical = true;
//! gain.caption = "1k".into();
//! gain.set_thumb('━');
//! // Leave the bottom row free. Set gain.height = Some(12) for a fixed cap.
//! let height = area.height.saturating_sub(1);
//! gain.render_scale(Rect::new(0, 0, 3, height), &mut buf,
//!     &[(12, "+12"), (0, "0"), (-12, "-12")]);
//! gain.render(Rect::new(4, 0, 6, height), &mut buf);
//! ```

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use ratatui::{buffer::Buffer, layout::Rect, style::Style};
use unicode_width::UnicodeWidthStr;

#[derive(Clone, Debug)]
pub struct Model {
    /// Vertical tracks fill the supplied rectangle unless capped by `height`.
    pub vertical: bool,
    /// Maximum height including the optional caption and readout.
    pub height: Option<u16>,
    /// Optional caption below the vertical readout.
    pub caption: String,
    min: i32,
    max: i32,
    value: i32,
    step: i32,
    pub suffix: String,
    thumb: char,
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
            vertical: false,
            height: None,
            caption: String::new(),
            min,
            max,
            value: value.clamp(min, max),
            step: 1,
            suffix: String::new(),
            thumb: '⚪',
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

    /// Select a printable handle occupying one or two terminal cells.
    /// Invalid or zero-width characters leave the previous handle intact.
    pub fn set_thumb(&mut self, thumb: char) -> bool {
        if !matches!(unicode_width::UnicodeWidthChar::width(thumb), Some(1 | 2)) {
            return false;
        }
        self.thumb = thumb;
        true
    }

    pub fn thumb(&self) -> char {
        self.thumb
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
        if self.vertical {
            self.render_vertical(area, buf);
            return;
        }
        let area = area.intersection(buf.area);
        if area.is_empty() {
            return;
        }
        let width = usize::from(area.width);
        let digits = self.min.to_string().len().max(self.max.to_string().len());
        let label = format!("{:>digits$}{}", self.value, self.suffix);
        let track = width.saturating_sub(label.width() + 1);
        let mut bytes = [0; 4];
        let handle = self.thumb.encode_utf8(&mut bytes);
        if track < handle.width() {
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
        let travel = track - handle.width();
        let thumb = ((offset * travel as i64 + span / 2) / span.max(1)) as u16;
        let x = area.x + thumb;
        for col in area.x..x {
            buf[(col, area.y)]
                .set_char('━')
                .set_style(self.filled_style);
        }
        buf.set_string(x, area.y, &*handle, self.thumb_style);
        let after = x + handle.width() as u16;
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

    fn vertical_area(&self, area: Rect, buf: &Buffer) -> Rect {
        let mut area = area.intersection(buf.area);
        area.height = area.height.min(self.height.unwrap_or(u16::MAX));
        area
    }

    fn row(&self, track: Rect, value: i32) -> u16 {
        let span = i64::from(self.max) - i64::from(self.min);
        let offset = i64::from(self.max) - i64::from(value);
        track.y
            + ((offset * i64::from(track.height.saturating_sub(1)) + span / 2) / span.max(1)) as u16
    }

    fn track(&self, mut area: Rect) -> Rect {
        area.height = area
            .height
            .saturating_sub(1 + u16::from(!self.caption.is_empty()));
        area
    }

    /// Render a separate, right-aligned axis for one or more vertical sliders.
    /// Tick values outside the range are ignored. Supply the same height as the slider.
    pub fn render_scale(&self, area: Rect, buf: &mut Buffer, labels: &[(i32, &str)]) {
        let track = self.track(self.vertical_area(area, buf));
        if track.is_empty() {
            return;
        }
        let mut used = Vec::new();
        for &(value, label) in labels {
            if !(self.min..=self.max).contains(&value) {
                continue;
            }
            let y = self.row(track, value);
            if used.contains(&y) {
                continue;
            }
            used.push(y);
            let width = label.width().min(track.width as usize);
            buf.set_stringn(
                track.right() - width as u16,
                y,
                label,
                width,
                self.value_style,
            );
        }
    }

    /// Fill the available height. Pass an inset rectangle to reserve margins.
    pub fn render_vertical(&self, area: Rect, buf: &mut Buffer) {
        let area = self.vertical_area(area, buf);
        if area.is_empty() {
            return;
        }
        let track = self.track(area);
        let w = usize::from(area.width);
        let center = |s: &str| area.x + (w.saturating_sub(s.width()) / 2) as u16;
        let thumb = self.thumb.to_string();
        let pos = self.row(track, self.value);
        for y in track.y..track.bottom() {
            let (s, style) = if y == pos {
                (
                    if thumb.width() <= w {
                        thumb.as_str()
                    } else {
                        "━"
                    },
                    self.thumb_style,
                )
            } else if y > pos {
                ("┃", self.filled_style)
            } else {
                ("│", self.track_style)
            };
            buf.set_stringn(center(s), y, s, w, style);
        }
        let readout = format!("{}{}", self.value, self.suffix);
        let y = track.bottom();
        for (row, text) in [
            (y, readout.as_str()),
            (y.saturating_add(1), self.caption.as_str()),
        ] {
            if row < area.bottom() {
                buf.set_stringn(area.x, row, " ".repeat(w), w, self.value_style);
                buf.set_stringn(center(text), row, text, w, self.value_style);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_track_and_axis_resize_together() {
        let mut s = Model::new(-12, 12, 0);
        s.vertical = true;
        s.caption = "1k".into();
        s.set_thumb('━');
        let mut b = Buffer::empty(Rect::new(0, 0, 9, 12));
        for height in [7, 11] {
            s.height = Some(height);
            s.render(Rect::new(4, 0, 5, 12), &mut b);
            s.render_scale(
                Rect::new(0, 0, 3, 12),
                &mut b,
                &[(12, "+12"), (0, "0"), (-12, "-12")],
            );
            assert_eq!(b[(6, (height - 3) / 2)].symbol(), "━");
            assert_eq!(b[(2, (height - 3) / 2)].symbol(), "0");
            assert_eq!(b[(0, height - 3)].symbol(), "-");
            assert_eq!(b[(5, height - 1)].symbol(), "1");
            assert_eq!(b[(6, height)].symbol(), " ");
        }
        s.handle_key(&KeyCode::End.into());
        s.render(b.area, &mut b);
        assert_eq!(b[(4, 0)].symbol(), "━");
        s.render(Rect::new(8, 11, 1, 1), &mut b);
    }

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
    fn one_cell_handle_reaches_both_ends() {
        let mut slider = Model::new(0, 100, 0);
        slider.suffix = "%".into();
        assert!(slider.set_thumb('┃'));
        assert!(!slider.set_thumb('\n'));
        assert!(!slider.set_thumb('\u{301}'));
        assert_eq!(slider.thumb(), '┃');
        let mut buf = Buffer::empty(Rect::new(0, 0, 10, 1));
        for (value, line) in [(0, "┃────   0%"), (50, "━━┃──  50%"), (100, "━━━━┃ 100%")]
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
