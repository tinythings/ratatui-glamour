//! Calendar and time picker widget.

use std::fmt;
use std::str::FromStr;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

/// A civil Gregorian date.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl Date {
    /// Construct a validated date.
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
            return None;
        }
        let max_day = days_in_month(year, month);
        if day == 0 || day > max_day {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// Number of days in a month.
    pub fn days_in_month(year: i32, month: u8) -> u8 {
        days_in_month(year, month)
    }

    /// Monday-based weekday index (`0` = Monday, `6` = Sunday).
    pub fn weekday_monday(self) -> u8 {
        (days_from_civil(self.year, self.month, self.day) + 3).rem_euclid(7) as u8
    }

    /// Move by days, keeping the result in the supported range.
    pub fn add_days(&mut self, days: i64) {
        let total = days_from_civil(self.year, self.month, self.day).saturating_add(days);
        if let Some(date) = Self::from_days_unchecked(total) {
            *self = date;
        }
    }

    /// Move by months, clamping the day to the target month's length.
    pub fn add_months(&mut self, months: i32) {
        let index = (self.year * 12 + i32::from(self.month) - 1).saturating_add(months);
        let year = index.div_euclid(12);
        let month = (index.rem_euclid(12) + 1) as u8;
        if !(1..=9999).contains(&year) {
            return;
        }
        let day = self.day.min(days_in_month(year, month));
        if let Some(date) = Self::new(year, month, day) {
            *self = date;
        }
    }

    fn from_days_unchecked(days: i64) -> Option<Self> {
        let (year, month, day) = civil_from_days(days);
        Self::new(year, month, day)
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

impl FromStr for Date {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut parts = value.split('-');
        let year = parts.next().and_then(|part| part.parse::<i32>().ok());
        let month = parts.next().and_then(|part| part.parse::<u8>().ok());
        let day = parts.next().and_then(|part| part.parse::<u8>().ok());
        if parts.next().is_some() || value.len() != 10 {
            return Err(());
        }
        match (year, month, day) {
            (Some(year), Some(month), Some(day)) => Self::new(year, month, day).ok_or(()),
            _ => Err(()),
        }
    }
}

/// A wall-clock time without a timezone.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Time {
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl Time {
    /// Construct a validated time.
    pub fn new(hour: u8, minute: u8, second: u8) -> Option<Self> {
        (hour < 24 && minute < 60 && second < 60).then_some(Self {
            hour,
            minute,
            second,
        })
    }

    fn component(&self, focus: Focus) -> Option<u8> {
        match focus {
            Focus::Hour => Some(self.hour),
            Focus::Minute => Some(self.minute),
            Focus::Second => Some(self.second),
            _ => None,
        }
    }

    fn set_component(&mut self, focus: Focus, value: u8) {
        match focus {
            Focus::Hour => self.hour = value % 24,
            Focus::Minute => self.minute = value % 60,
            Focus::Second => self.second = value % 60,
            _ => {}
        }
    }

    fn step_component(&mut self, focus: Focus, delta: i8) {
        let Some(value) = self.component(focus) else {
            return;
        };
        let (max, current) = match focus {
            Focus::Hour => (24i16, i16::from(value)),
            Focus::Minute | Focus::Second => (60i16, i16::from(value)),
            _ => return,
        };
        let next = (current + i16::from(delta)).rem_euclid(max) as u8;
        self.set_component(focus, next);
    }
}

impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
    }
}

impl FromStr for Time {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut parts = value.split(':');
        let hour = parts.next().and_then(|part| part.parse::<u8>().ok());
        let minute = parts.next().and_then(|part| part.parse::<u8>().ok());
        let second = parts.next().and_then(|part| part.parse::<u8>().ok());
        if parts.next().is_some() || value.len() != 8 {
            return Err(());
        }
        match (hour, minute, second) {
            (Some(hour), Some(minute), Some(second)) => Self::new(hour, minute, second).ok_or(()),
            _ => Err(()),
        }
    }
}

/// Focused control inside the calendar popup.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Focus {
    Calendar,
    Month,
    Year,
    Hour,
    Minute,
    Second,
    Confirm,
    Cancel,
}

/// Result of handling a key.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// Key was not handled.
    None,
    /// Model state changed and should be redrawn.
    Changed,
    /// User confirmed the selected date and time.
    Confirmed,
    /// User cancelled the popup.
    Cancelled,
}

/// Visual styles for the calendar widget.
#[derive(Clone, Debug)]
pub struct Styles {
    pub month: Style,
    pub focused_header: Style,
    pub arrow: Style,
    pub weekday: Style,
    pub day: Style,
    pub today: Style,
    pub selected: Style,
    pub outside_month: Style,
    pub time_label: Style,
    pub time_value: Style,
    pub focused_time: Style,
    pub context: Style,
    pub hint: Style,
}

impl Default for Styles {
    fn default() -> Self {
        Self {
            month: Style::default()
                .fg(Color::Indexed(252))
                .add_modifier(Modifier::BOLD),
            focused_header: Style::default()
                .fg(Color::Indexed(235))
                .bg(Color::Indexed(212))
                .add_modifier(Modifier::BOLD),
            arrow: Style::default().fg(Color::Indexed(141)),
            weekday: Style::default().fg(Color::Indexed(244)),
            day: Style::default().fg(Color::Indexed(252)),
            today: Style::default()
                .fg(Color::Indexed(114))
                .add_modifier(Modifier::UNDERLINED),
            selected: Style::default()
                .fg(Color::Indexed(212))
                .add_modifier(Modifier::BOLD | Modifier::REVERSED),
            outside_month: Style::default().fg(Color::Indexed(240)),
            time_label: Style::default().fg(Color::Indexed(244)),
            time_value: Style::default().fg(Color::Indexed(252)),
            focused_time: Style::default()
                .fg(Color::Indexed(212))
                .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            context: Style::default().fg(Color::Indexed(244)),
            hint: Style::default().fg(Color::Indexed(240)),
        }
    }
}

/// Calendar and time picker model.
#[derive(Clone, Debug)]
pub struct Model {
    pub selected: Date,
    pub today: Date,
    pub view_year: i32,
    pub view_month: u8,
    pub time: Time,
    pub focus: Focus,
    pub timezone: Option<String>,
    pub show_time: bool,
    pub styles: Styles,
    digit_buffer: Option<String>,
}

impl Model {
    /// Build a picker initialized to one date and time.
    pub fn new(selected: Date, today: Date, time: Time) -> Self {
        Self {
            selected,
            today,
            view_year: selected.year,
            view_month: selected.month,
            time,
            focus: Focus::Calendar,
            timezone: None,
            show_time: true,
            styles: Styles::default(),
            digit_buffer: None,
        }
    }

    /// With an optional timezone label shown below the time row.
    pub fn with_timezone(mut self, timezone: impl Into<String>) -> Self {
        self.timezone = Some(timezone.into());
        self
    }

    /// Number of rows needed by [`Self::render`].
    pub fn height(&self) -> u16 {
        let mut height = 1 + 1 + 6; // header, weekday row, six weeks
        if self.show_time {
            height += 1;
        }
        if self.timezone.is_some() {
            height += 1;
        }
        height += 2; // hints
        height
    }

    /// Preferred inner width.
    pub fn width(&self) -> u16 {
        52
    }

    fn sync_view_to_selected(&mut self) {
        self.view_year = self.selected.year;
        self.view_month = self.selected.month;
    }

    fn focus_order(&self) -> Vec<Focus> {
        let mut order = vec![Focus::Calendar, Focus::Month, Focus::Year];
        if self.show_time {
            order.extend([Focus::Hour, Focus::Minute, Focus::Second]);
        }
        order.extend([Focus::Confirm, Focus::Cancel]);
        order
    }

    fn cycle_focus(&mut self, backwards: bool) {
        let order = self.focus_order();
        let Some(index) = order.iter().position(|focus| *focus == self.focus) else {
            self.focus = Focus::Calendar;
            return;
        };
        let next = if backwards {
            (index + order.len() - 1) % order.len()
        } else {
            (index + 1) % order.len()
        };
        self.focus = order[next];
        self.digit_buffer = None;
    }

    fn set_focus(&mut self, focus: Focus) {
        self.focus = focus;
        self.digit_buffer = None;
    }

    fn move_left(&mut self) {
        match self.focus {
            Focus::Calendar => {
                self.selected.add_days(-1);
                self.sync_view_to_selected();
            }
            Focus::Month => self.set_focus(Focus::Calendar),
            Focus::Year => self.set_focus(Focus::Month),
            Focus::Hour => self.set_focus(Focus::Year),
            Focus::Minute => self.set_focus(Focus::Hour),
            Focus::Second => self.set_focus(Focus::Minute),
            Focus::Confirm => {
                self.set_focus(if self.show_time {
                    Focus::Second
                } else {
                    Focus::Year
                });
            }
            Focus::Cancel => self.set_focus(Focus::Confirm),
        }
    }

    fn move_right(&mut self) {
        match self.focus {
            Focus::Calendar => {
                self.selected.add_days(1);
                self.sync_view_to_selected();
            }
            Focus::Month => self.set_focus(Focus::Year),
            Focus::Year => {
                self.set_focus(if self.show_time {
                    Focus::Hour
                } else {
                    Focus::Confirm
                });
            }
            Focus::Hour => self.set_focus(Focus::Minute),
            Focus::Minute => self.set_focus(Focus::Second),
            Focus::Second => self.set_focus(Focus::Confirm),
            Focus::Confirm => self.set_focus(Focus::Cancel),
            Focus::Cancel => {}
        }
    }

    fn handle_digit(&mut self, digit: char) -> bool {
        let Some(value) = digit.to_digit(10) else {
            return false;
        };
        match self.focus {
            Focus::Month => {
                let combined = self
                    .digit_buffer
                    .as_deref()
                    .and_then(|buffer| format!("{buffer}{value}").parse::<u8>().ok());
                let (next, finished) = match combined {
                    Some(number) if (1..=12).contains(&number) => (number, true),
                    _ => (value as u8, false),
                };
                if (1..=12).contains(&next) {
                    self.selected
                        .add_months(i32::from(next) - i32::from(self.selected.month));
                    self.sync_view_to_selected();
                }
                self.digit_buffer = if finished {
                    None
                } else {
                    Some(format!("{next}"))
                };
                true
            }
            Focus::Year => {
                let buffer = format!(
                    "{}{value}",
                    self.digit_buffer.as_deref().unwrap_or_default()
                );
                let parsed = buffer.parse::<i32>().ok();
                if let Some(year) = parsed
                    && (1..=9999).contains(&year)
                {
                    self.selected.year = year;
                    self.selected.day = self
                        .selected
                        .day
                        .min(days_in_month(year, self.selected.month));
                    self.sync_view_to_selected();
                }
                self.digit_buffer = if buffer.len() >= 4 {
                    None
                } else {
                    Some(buffer)
                };
                true
            }
            Focus::Hour | Focus::Minute | Focus::Second => {
                let max = match self.focus {
                    Focus::Hour => 23,
                    _ => 59,
                };
                let combined = self
                    .digit_buffer
                    .as_deref()
                    .and_then(|buffer| format!("{buffer}{value}").parse::<u8>().ok());
                let (next, finished) = match combined {
                    Some(number) if number <= max => (number, true),
                    _ => (value as u8, false),
                };
                self.time.set_component(self.focus, next);
                self.digit_buffer = if finished {
                    None
                } else {
                    Some(format!("{next}"))
                };
                true
            }
            _ => false,
        }
    }

    /// Handle one key and report what the frontend should do.
    pub fn handle_key(&mut self, event: &KeyEvent) -> Outcome {
        if matches!(event.code, KeyCode::Esc) {
            return Outcome::Cancelled;
        }
        let shift = event.modifiers.contains(KeyModifiers::SHIFT);
        match event.code {
            KeyCode::Tab => {
                self.cycle_focus(shift);
                Outcome::Changed
            }
            KeyCode::BackTab => {
                self.cycle_focus(true);
                Outcome::Changed
            }
            KeyCode::Left => {
                self.move_left();
                Outcome::Changed
            }
            KeyCode::Right => {
                self.move_right();
                Outcome::Changed
            }
            KeyCode::Up | KeyCode::Down => {
                let delta = if matches!(event.code, KeyCode::Up) {
                    -1
                } else {
                    1
                };
                match self.focus {
                    Focus::Calendar => {
                        self.selected.add_days(i64::from(delta) * 7);
                        self.sync_view_to_selected();
                    }
                    Focus::Month => {
                        self.selected.add_months(i32::from(delta));
                        self.sync_view_to_selected();
                        self.digit_buffer = None;
                    }
                    Focus::Year => {
                        self.selected.add_months(i32::from(delta) * 12);
                        self.sync_view_to_selected();
                        self.digit_buffer = None;
                    }
                    Focus::Hour | Focus::Minute | Focus::Second => {
                        self.time.step_component(self.focus, delta);
                        self.digit_buffer = None;
                    }
                    _ => {}
                }
                Outcome::Changed
            }
            KeyCode::PageUp | KeyCode::PageDown => {
                let delta = if matches!(event.code, KeyCode::PageUp) {
                    -1
                } else {
                    1
                };
                match self.focus {
                    Focus::Year => {
                        self.selected.add_months(delta * 12);
                        self.sync_view_to_selected();
                        self.digit_buffer = None;
                    }
                    Focus::Calendar | Focus::Month => {
                        self.selected.add_months(delta);
                        self.sync_view_to_selected();
                        self.digit_buffer = None;
                    }
                    _ => {}
                }
                Outcome::Changed
            }
            KeyCode::Home => {
                self.selected = self.today;
                self.sync_view_to_selected();
                Outcome::Changed
            }
            KeyCode::Enter => match self.focus {
                Focus::Cancel => Outcome::Cancelled,
                _ => Outcome::Confirmed,
            },
            KeyCode::Char(' ') if matches!(self.focus, Focus::Confirm | Focus::Cancel) => {
                match self.focus {
                    Focus::Cancel => Outcome::Cancelled,
                    _ => Outcome::Confirmed,
                }
            }
            KeyCode::Char('m' | 'M') => {
                self.set_focus(Focus::Month);
                Outcome::Changed
            }
            KeyCode::Char('y' | 'Y') => {
                self.set_focus(Focus::Year);
                Outcome::Changed
            }
            KeyCode::Char(character)
                if character.is_ascii_digit()
                    && matches!(
                        self.focus,
                        Focus::Month | Focus::Year | Focus::Hour | Focus::Minute | Focus::Second
                    ) =>
            {
                if self.handle_digit(character) {
                    Outcome::Changed
                } else {
                    Outcome::None
                }
            }
            KeyCode::Backspace
                if matches!(self.focus, Focus::Hour | Focus::Minute | Focus::Second) =>
            {
                self.time.set_component(self.focus, 0);
                self.digit_buffer = None;
                Outcome::Changed
            }
            _ => Outcome::None,
        }
    }

    fn grid_start(&self) -> Date {
        let first = Date::new(self.view_year, self.view_month, 1).unwrap_or(self.selected);
        let mut start = first;
        start.add_days(-i64::from(first.weekday_monday()));
        start
    }

    fn cell_style(&self, date: Date, in_view: bool) -> Style {
        if date == self.selected {
            self.styles.selected
        } else if date == self.today {
            self.styles.today
        } else if in_view {
            self.styles.day
        } else {
            self.styles.outside_month
        }
    }

    fn center_line(area: Rect, buf: &mut Buffer, y: u16, line: Line<'static>) {
        let width = line.width() as u16;
        let x = area.x + area.width.saturating_sub(width) / 2;
        buf.set_line(
            x,
            y,
            &line,
            area.width.saturating_sub(x.saturating_sub(area.x)),
        );
    }

    fn render_lines(&self) -> Vec<Line<'static>> {
        let month_names = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        let month = month_names
            .get(self.view_month.saturating_sub(1) as usize)
            .copied()
            .unwrap_or("");
        let mut lines = Vec::new();
        let month_style = if self.focus == Focus::Month {
            self.styles.focused_header
        } else {
            self.styles.month
        };
        let year_style = if self.focus == Focus::Year {
            self.styles.focused_header
        } else {
            self.styles.month
        };
        lines.push(Line::from(vec![
            Span::styled("◀  ", self.styles.arrow),
            Span::styled(month.to_owned(), month_style),
            Span::raw(" "),
            Span::styled(self.view_year.to_string(), year_style),
            Span::styled("  ▶", self.styles.arrow),
        ]));
        lines.push(Line::from(vec![Span::styled(
            "Mo Tu We Th Fr Sa Su ",
            self.styles.weekday,
        )]));
        let mut day = self.grid_start();
        for _week in 0..6 {
            let mut spans = Vec::new();
            for _column in 0..7 {
                let in_view = day.year == self.view_year && day.month == self.view_month;
                let style = self.cell_style(day, in_view);
                spans.push(Span::styled(format!("{:2} ", day.day), style));
                day.add_days(1);
            }
            lines.push(Line::from(spans));
        }
        if self.show_time {
            let hour_style = if self.focus == Focus::Hour {
                self.styles.focused_time
            } else {
                self.styles.time_value
            };
            let minute_style = if self.focus == Focus::Minute {
                self.styles.focused_time
            } else {
                self.styles.time_value
            };
            let second_style = if self.focus == Focus::Second {
                self.styles.focused_time
            } else {
                self.styles.time_value
            };
            lines.push(Line::from(vec![
                Span::styled("Time   ", self.styles.time_label),
                Span::styled(format!("{:02}", self.time.hour), hour_style),
                Span::styled(" : ", self.styles.time_label),
                Span::styled(format!("{:02}", self.time.minute), minute_style),
                Span::styled(" : ", self.styles.time_label),
                Span::styled(format!("{:02}", self.time.second), second_style),
            ]));
        }
        if let Some(timezone) = &self.timezone {
            lines.push(Line::from(vec![
                Span::styled("Zone   ", self.styles.time_label),
                Span::styled(timezone.clone(), self.styles.context),
            ]));
        }
        lines.push(Line::from(Span::styled(
            "Arrows move · PgUp/Dn change selected Month/Year",
            self.styles.hint,
        )));
        lines.push(Line::from(Span::styled(
            "Tab/y select · type month/year/time · Enter OK · Esc cancel",
            self.styles.hint,
        )));
        lines
    }

    /// Render the widget into an area.
    pub fn render(&self, area: Rect, buf: &mut Buffer) {
        let lines = self.render_lines();
        for (offset, line) in lines.into_iter().enumerate() {
            let y = area.y.saturating_add(offset as u16);
            if y >= area.bottom() {
                break;
            }
            Self::center_line(area, buf, y, line);
        }
    }
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let mut year = i64::from(year);
    let month = i64::from(month);
    let day = i64::from(day);
    year -= i64::from(month <= 2);
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let adjusted_month = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * adjusted_month + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(days: i64) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year + i64::from(month <= 2);
    (year as i32, month as u8, day as u8)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyModifiers;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn date(year: i32, month: u8, day: u8) -> Date {
        Date::new(year, month, day).expect("date")
    }

    #[test]
    fn date_parsing_and_arithmetic() {
        assert_eq!("2026-12-26".parse::<Date>(), Ok(date(2026, 12, 26)));
        assert!("2026-02-29".parse::<Date>().is_err());
        assert_eq!("2028-02-29".parse::<Date>(), Ok(date(2028, 2, 29)));
        let mut value = date(2026, 1, 31);
        value.add_months(1);
        assert_eq!(value, date(2026, 2, 28));
        value.add_months(-1);
        assert_eq!(value, date(2026, 1, 28));
        assert_eq!(date(2026, 12, 26).weekday_monday(), 5); // Saturday
    }

    #[test]
    fn calendar_navigation_and_time_rollover() {
        let today = date(2026, 12, 26);
        let mut model = Model::new(today, today, Time::new(23, 59, 58).expect("time"));
        assert_eq!(model.handle_key(&key(KeyCode::Right)), Outcome::Changed);
        assert_eq!(model.selected, date(2026, 12, 27));
        assert_eq!(model.handle_key(&key(KeyCode::PageDown)), Outcome::Changed);
        assert_eq!(model.view_month, 1);
        assert_eq!(model.selected, date(2027, 1, 27));
        assert_eq!(model.handle_key(&key(KeyCode::Tab)), Outcome::Changed);
        assert_eq!(model.focus, Focus::Month);
        assert_eq!(model.handle_key(&key(KeyCode::Up)), Outcome::Changed);
        assert_eq!(model.selected, date(2026, 12, 27));
        assert_eq!(model.handle_key(&key(KeyCode::Down)), Outcome::Changed);
        assert_eq!(model.selected, date(2027, 1, 27));
        assert_eq!(model.handle_key(&key(KeyCode::Right)), Outcome::Changed);
        assert_eq!(model.focus, Focus::Year);
        assert_eq!(model.handle_key(&key(KeyCode::Up)), Outcome::Changed);
        assert_eq!(model.selected.year, 2026);
        model.set_focus(Focus::Hour);
        assert_eq!(model.handle_key(&key(KeyCode::Up)), Outcome::Changed);
        assert_eq!(model.time.hour, 22);
        model.set_focus(Focus::Minute);
        model.handle_key(&key(KeyCode::Down));
        assert_eq!(model.time.minute, 0);
        model.set_focus(Focus::Second);
        model.handle_key(&key(KeyCode::Down));
        assert_eq!(model.time.second, 59);
        assert_eq!(model.handle_key(&key(KeyCode::Home)), Outcome::Changed);
        assert_eq!(model.selected, today);
    }

    #[test]
    fn month_and_year_can_be_typed_directly() {
        let today = date(2026, 12, 26);
        let mut model = Model::new(today, today, Time::new(10, 30, 0).expect("time"));
        model.set_focus(Focus::Month);
        model.handle_key(&key(KeyCode::Char('0')));
        model.handle_key(&key(KeyCode::Char('3')));
        assert_eq!(model.selected, date(2026, 3, 26));
        assert_eq!(model.view_month, 3);
        model.set_focus(Focus::Year);
        for digit in ['1', '9', '9', '0'] {
            assert_eq!(
                model.handle_key(&key(KeyCode::Char(digit))),
                Outcome::Changed
            );
        }
        assert_eq!(model.selected, date(1990, 3, 26));
        assert_eq!(model.view_year, 1990);
        model.set_focus(Focus::Month);
        assert_eq!(model.handle_key(&key(KeyCode::PageDown)), Outcome::Changed);
        assert_eq!(model.selected, date(1990, 4, 26));
        assert_eq!(model.handle_key(&key(KeyCode::PageUp)), Outcome::Changed);
        assert_eq!(model.selected, date(1990, 3, 26));
        model.set_focus(Focus::Year);
        assert_eq!(model.handle_key(&key(KeyCode::PageDown)), Outcome::Changed);
        assert_eq!(model.selected.year, 1991);
        assert_eq!(model.handle_key(&key(KeyCode::PageUp)), Outcome::Changed);
        assert_eq!(model.selected.year, 1990);
    }

    #[test]
    fn digits_edit_time_segments_and_enter_confirms() {
        let today = date(2026, 12, 26);
        let mut model = Model::new(today, today, Time::new(0, 0, 0).expect("time"));
        model.set_focus(Focus::Hour);
        assert_eq!(model.handle_key(&key(KeyCode::Char('1'))), Outcome::Changed);
        assert_eq!(model.time.hour, 1);
        assert_eq!(model.handle_key(&key(KeyCode::Char('2'))), Outcome::Changed);
        assert_eq!(model.time.hour, 12);
        model.set_focus(Focus::Confirm);
        assert_eq!(model.handle_key(&key(KeyCode::Enter)), Outcome::Confirmed);
        model.set_focus(Focus::Cancel);
        assert_eq!(model.handle_key(&key(KeyCode::Enter)), Outcome::Cancelled);
        assert_eq!(model.handle_key(&key(KeyCode::Esc)), Outcome::Cancelled);
    }

    #[test]
    fn renders_six_week_grid_time_and_hints() {
        let today = date(2026, 12, 26);
        let mut model = Model::new(today, today, Time::new(9, 5, 7).expect("time"));
        model.timezone = Some("Europe/Helsinki".to_owned());
        let mut buffer = Buffer::empty(Rect::new(0, 0, 60, 14));
        model.render(buffer.area, &mut buffer);
        let text = buffer
            .content
            .chunks(buffer.area.width as usize)
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("December 2026"), "{text}");
        assert!(text.contains("Mo Tu We Th Fr Sa Su"), "{text}");
        assert!(text.contains("Time   09 : 05 : 07"), "{text}");
        assert!(text.contains("Europe/Helsinki"), "{text}");
        assert!(text.contains("type month/year/time"), "{text}");
        assert!(text.contains("change selected Month/Year"), "{text}");
        assert!(text.contains("Enter OK"), "{text}");
    }
}
