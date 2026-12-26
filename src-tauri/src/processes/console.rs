//! Bounded console history.

use serde::Serialize;
use std::collections::VecDeque;

pub const CAPACITY: usize = 5000;
/// Anything longer is a runaway line and would stall the interface.
const MAX_LINE: usize = 8000;

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Stream {
    Stdout,
    Stderr,
    /// Commands sent from EmberHost.
    Input,
    /// EmberHost's own messages.
    System,
}

#[derive(Debug, Clone, Serialize)]
pub struct Line {
    pub seq: u64,
    pub time: i64,
    pub stream: Stream,
    pub text: String,
}

#[derive(Default)]
pub struct Console {
    lines: VecDeque<Line>,
    next: u64,
    /// Lines not yet delivered to the interface.
    pending: Vec<Line>,
}

impl Console {
    pub fn push(&mut self, stream: Stream, text: &str) {
        let mut text = text.trim_end_matches(['\r', '\n']).to_string();
        if text.len() > MAX_LINE {
            let cut = (0..=MAX_LINE).rev().find(|i| text.is_char_boundary(*i)).unwrap_or(0);
            text.truncate(cut);
            text.push('…');
        }
        let line = Line { seq: self.next, time: chrono::Utc::now().timestamp_millis(), stream, text };
        self.next += 1;
        if self.lines.len() == CAPACITY {
            self.lines.pop_front();
        }
        if self.pending.len() == CAPACITY {
            self.pending.remove(0);
        }
        self.pending.push(line.clone());
        self.lines.push_back(line);
    }
    pub fn take_pending(&mut self) -> Vec<Line> {
        std::mem::take(&mut self.pending)
    }
    pub fn snapshot(&self) -> Vec<Line> {
        self.lines.iter().cloned().collect()
    }
    /// The last `n` lines without colour codes, for crash reports.
    pub fn tail(&self, n: usize) -> Vec<String> {
        self.lines.iter().skip(self.lines.len().saturating_sub(n)).map(|l| super::log_parser::plain(&l.text)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_bounded_and_counts_on() {
        let mut c = Console::default();
        for i in 0..CAPACITY + 10 {
            c.push(Stream::Stdout, &format!("l{i}\r\n"));
        }
        let s = c.snapshot();
        assert_eq!(s.len(), CAPACITY);
        assert_eq!(s.last().unwrap().seq, (CAPACITY + 9) as u64);
        assert_eq!(c.tail(1), [format!("l{}", CAPACITY + 9)]);
        c.push(Stream::Stdout, &"é".repeat(9000));
        assert!(c.tail(1)[0].len() <= MAX_LINE + 3);
    }
}
