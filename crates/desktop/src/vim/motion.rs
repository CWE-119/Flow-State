use std::ops::Range;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Motion {
    Left,
    Down,
    Up,
    Right,
    Word,
    BackWord,
    EndWord,
    LineStart,
    Nonblank,
    LineEnd,
    FirstLine,
    LastLine,
}

impl Motion {
    pub(super) fn vertical(self) -> bool {
        matches!(self, Self::Up | Self::Down)
    }

    pub(super) fn linewise(self) -> bool {
        self.vertical() || matches!(self, Self::FirstLine | Self::LastLine)
    }

    pub(super) fn inclusive(self) -> bool {
        matches!(self, Self::EndWord | Self::LineEnd)
    }

    pub(super) fn target(
        self,
        text: &str,
        at: usize,
        count: Option<usize>,
        column: &mut Option<usize>,
    ) -> usize {
        let steps = count.unwrap_or(1);
        if self.vertical() {
            let column = *column
                .get_or_insert_with(|| text[line_start(text, at)..at].graphemes(true).count());
            let start = move_lines(text, at, steps, self == Self::Down);
            return text[start..line_end(text, start)]
                .grapheme_indices(true)
                .nth(column)
                .map_or_else(|| line_end(text, start), |(offset, _)| start + offset);
        }
        *column = None;
        match self {
            Self::LineStart => line_start(text, at),
            Self::Nonblank => nonblank(text, at),
            Self::LineEnd => {
                let start = move_lines(text, at, steps.saturating_sub(1), true);
                last_on_line(text, start)
            }
            Self::FirstLine | Self::LastLine => {
                let start = match (self, count) {
                    (_, Some(line)) => move_lines(text, 0, line.saturating_sub(1), true),
                    (Self::LastLine, None) => line_start(text, text.len()),
                    _ => 0,
                };
                nonblank(text, start)
            }
            _ => {
                let mut at = at;
                for _ in 0..steps {
                    let target = match self {
                        Self::Left => previous(text, at).max(line_start(text, at)),
                        Self::Right => next(text, at).min(line_end(text, at)),
                        Self::Word => next_word(text, at),
                        Self::BackWord => previous_word(text, at),
                        Self::EndWord => word_end(text, skip_space(text, next(text, at))),
                        _ => at,
                    };
                    if at == target {
                        break;
                    }
                    at = target;
                }
                at
            }
        }
    }
}

pub(super) fn previous(text: &str, at: usize) -> usize {
    GraphemeCursor::new(at, text.len(), true)
        .prev_boundary(text, 0)
        .ok()
        .flatten()
        .unwrap_or(0)
}

pub(super) fn next(text: &str, at: usize) -> usize {
    GraphemeCursor::new(at, text.len(), true)
        .next_boundary(text, 0)
        .ok()
        .flatten()
        .unwrap_or(text.len())
}

pub(super) fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |index| index + 1)
}

pub(super) fn line_end(text: &str, at: usize) -> usize {
    let end = text[at..].find('\n').map_or(text.len(), |index| at + index);
    if end > at && text.as_bytes()[end - 1] == b'\r' && end < text.len() {
        end - 1
    } else {
        end
    }
}

pub(super) fn following_line(text: &str, at: usize) -> Option<usize> {
    text[at..].find('\n').map(|index| at + index + 1)
}

pub(super) fn last_on_line(text: &str, at: usize) -> usize {
    let end = line_end(text, at);
    previous(text, end).max(line_start(text, at))
}

pub(super) fn nonblank(text: &str, at: usize) -> usize {
    let start = line_start(text, at);
    let line = &text[start..line_end(text, start)];
    start + line.len() - line.trim_start().len()
}

pub(super) fn normal(text: &str, at: usize) -> usize {
    let mut cursor = GraphemeCursor::new(at, text.len(), true);
    let at = if cursor.is_boundary(text, 0) == Ok(true) {
        at
    } else {
        previous(text, at)
    };
    at.min(last_on_line(text, at))
}

pub(super) fn move_lines(text: &str, at: usize, steps: usize, down: bool) -> usize {
    let mut start = line_start(text, at);
    for _ in 0..steps {
        if down {
            let Some(following) = following_line(text, start) else {
                break;
            };
            start = following;
        } else if start > 0 {
            start = line_start(text, start - 1);
        } else {
            break;
        }
    }
    start
}

pub(super) fn lines(text: &str, a: usize, b: usize) -> Range<usize> {
    line_start(text, a.min(b))..following_line(text, a.max(b)).unwrap_or(text.len())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Space,
    Word,
    Punctuation,
}

fn kind(text: &str, at: usize) -> Option<Kind> {
    text[at..].chars().next().map(|ch| match ch {
        ch if ch.is_whitespace() => Kind::Space,
        ch if ch.is_alphanumeric() || ch == '_' => Kind::Word,
        _ => Kind::Punctuation,
    })
}

fn skip_space(text: &str, mut at: usize) -> usize {
    while kind(text, at) == Some(Kind::Space) {
        at = next(text, at);
    }
    at
}

fn next_word(text: &str, at: usize) -> usize {
    let end = if kind(text, at) == Some(Kind::Space) {
        at
    } else {
        next(text, word_end(text, at))
    };
    skip_space(text, end)
}

fn previous_word(text: &str, at: usize) -> usize {
    let mut at = previous(text, at);
    while at > 0 && kind(text, at) == Some(Kind::Space) {
        at = previous(text, at);
    }
    while at > 0 {
        let before = previous(text, at);
        if kind(text, before) != kind(text, at) {
            break;
        }
        at = before;
    }
    at
}

pub(super) fn word_end(text: &str, mut at: usize) -> usize {
    let word = kind(text, at);
    while let Some(next_kind) = kind(text, next(text, at)) {
        if Some(next_kind) != word {
            break;
        }
        at = next(text, at);
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logical_lines_and_words_keep_unicode_graphemes_together() {
        let text = "  e\u{301}lan, βeta\r\nx\nlong line";
        let at = "  ".len();
        let mut column = None;
        assert_eq!(&text[at..next(text, at)], "e\u{301}");
        assert_eq!(normal(text, at + 1), at);
        assert_eq!(
            Motion::Word.target(text, at, None, &mut column),
            "  e\u{301}lan".len()
        );
        let beta = "  e\u{301}lan, ".len();
        let short = Motion::Down.target(text, beta, None, &mut column);
        assert_eq!(normal(text, short), "  e\u{301}lan, βeta\r\n".len());
        let long = Motion::Down.target(text, short, None, &mut column);
        assert_eq!(&text[long..], "e");
        assert_eq!(
            Motion::LastLine.target(text, 0, Some(2), &mut column),
            text.find('x').unwrap()
        );
    }
}
