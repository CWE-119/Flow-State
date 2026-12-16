use std::ops::Range;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

#[derive(Clone, Copy)]
pub(super) struct Find {
    pub forward: bool,
    pub till: bool,
    pub character: char,
}

impl Find {
    pub(super) fn target(self, text: &str, at: usize, count: usize, repeat: bool) -> Option<usize> {
        let hit = |(_, cluster): &(usize, &str)| cluster.starts_with(self.character);
        // Repeating t or T must skip the match that left us next to it.
        let skip_adjacent = self.till && repeat;
        if self.forward {
            let end = line_end(text, at);
            let start = next(text, at).min(end);
            let (offset, _) = text[start..end]
                .grapheme_indices(true)
                .filter(hit)
                .filter(|(i, _)| !skip_adjacent || *i != 0)
                .nth(count - 1)?;
            let found = start + offset;
            Some(if self.till {
                previous(text, found)
            } else {
                found
            })
        } else {
            let start = line_start(text, at);
            let (offset, _) = text[start..at]
                .grapheme_indices(true)
                .rev()
                .filter(hit)
                .filter(|(i, _)| !skip_adjacent || next(text, start + *i) != at)
                .nth(count - 1)?;
            let found = start + offset;
            Some(if self.till { next(text, found) } else { found })
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Motion {
    Left,
    Down,
    Up,
    Right,
    Word,
    BackWord,
    EndWord,
    BigWord,
    BackBigWord,
    EndBigWord,
    ParagraphBack,
    ParagraphForward,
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
        matches!(self, Self::EndWord | Self::EndBigWord | Self::LineEnd)
    }

    pub(super) fn target(
        self,
        text: &str,
        at: usize,
        count: Option<usize>,
        column: &mut Option<usize>,
    ) -> usize {
        let steps = count.unwrap_or(1).max(1);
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
            Self::Left | Self::Right => {
                // Scan the line once, even for a large numeric prefix.
                if self == Self::Left {
                    let start = line_start(text, at);
                    text[start..at]
                        .grapheme_indices(true)
                        .rev()
                        .nth(steps - 1)
                        .map_or(start, |(offset, _)| start + offset)
                } else {
                    let end = line_end(text, at);
                    text[at..end]
                        .grapheme_indices(true)
                        .nth(steps)
                        .map_or(end, |(offset, _)| at + offset)
                }
            }
            _ => {
                let mut at = at;
                for _ in 0..steps {
                    let target = match self {
                        Self::Word | Self::BigWord => next_word(text, at, self == Self::BigWord),
                        Self::BackWord | Self::BackBigWord => {
                            previous_word(text, at, self == Self::BackBigWord)
                        }
                        Self::EndWord | Self::EndBigWord => word_end(
                            text,
                            skip_space(text, next(text, at)),
                            self == Self::EndBigWord,
                        ),
                        Self::ParagraphBack | Self::ParagraphForward => {
                            paragraph(text, at, self == Self::ParagraphForward)
                        }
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

fn paragraph(text: &str, at: usize, forward: bool) -> usize {
    let mut start = line_start(text, at);
    let mut in_text = line_end(text, start) > start;
    loop {
        let target = move_lines(text, start, 1, forward);
        if target == start {
            return if forward { text.len() } else { 0 };
        }
        start = target;
        if line_end(text, start) != start {
            in_text = true;
        } else if in_text {
            return start;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Space,
    Word,
    Punctuation,
}

fn kind(text: &str, at: usize, big: bool) -> Option<Kind> {
    text[at..].chars().next().map(|ch| match ch {
        ch if ch.is_whitespace() => Kind::Space,
        ch if big || ch.is_alphanumeric() || ch == '_' => Kind::Word,
        _ => Kind::Punctuation,
    })
}

fn skip_space(text: &str, mut at: usize) -> usize {
    while kind(text, at, false) == Some(Kind::Space) {
        at = next(text, at);
    }
    at
}

fn next_word(text: &str, at: usize, big: bool) -> usize {
    let end = if kind(text, at, big) == Some(Kind::Space) {
        at
    } else {
        next(text, word_end(text, at, big))
    };
    skip_space(text, end)
}

fn previous_word(text: &str, at: usize, big: bool) -> usize {
    let mut at = previous(text, at);
    while at > 0 && kind(text, at, big) == Some(Kind::Space) {
        at = previous(text, at);
    }
    word_start(text, at, big)
}

fn word_start(text: &str, mut at: usize, big: bool) -> usize {
    let word = kind(text, at, big);
    while at > 0 {
        let before = previous(text, at);
        if kind(text, before, big) != word {
            break;
        }
        at = before;
    }
    at
}

pub(super) fn word_end(text: &str, mut at: usize, big: bool) -> usize {
    let word = kind(text, at, big);
    while let Some(next_kind) = kind(text, next(text, at), big) {
        if Some(next_kind) != word {
            break;
        }
        at = next(text, at);
    }
    at
}

/// Inner and around-word objects stay on the current line. Prefer trailing
/// whitespace for "around", and fall back to leading whitespace at line end.
pub(super) fn word_object(
    text: &str,
    at: usize,
    big: bool,
    around: bool,
    count: usize,
) -> Range<usize> {
    let base = line_start(text, at);
    let line = &text[base..line_end(text, at)];
    let at = at - base;
    if at >= line.len() {
        return base + at..base + at;
    }
    let mut start = word_start(line, at, big);
    let mut end = next(line, word_end(line, at, big));
    let on_space = kind(line, at, big) == Some(Kind::Space);
    for _ in 0..count.saturating_sub(1) + usize::from(around && on_space) {
        let word = skip_space(line, end);
        if word == line.len() {
            break;
        }
        end = next(line, word_end(line, word, big));
    }
    if around && !on_space {
        let after = skip_space(line, end);
        if after == end && start > 0 && kind(line, previous(line, start), big) == Some(Kind::Space)
        {
            start = word_start(line, previous(line, start), big);
        }
        end = after;
    }
    base + start..base + end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn punctuation_and_blank_lines_define_distinct_motion_boundaries() {
        let text = "α=5.0   e\u{301}lan\r\n\r\n\r\ntwo\n\nthree";
        let second = text.find("two").unwrap();
        let separator = text.find("\r\n\r\n").unwrap() + 2;
        let target = |motion: Motion, at, count| motion.target(text, at, Some(count), &mut None);
        assert_eq!(target(Motion::Word, 0, 1), "α".len());
        assert_eq!(target(Motion::BigWord, 0, 1), text.find('e').unwrap());
        assert_eq!(target(Motion::EndBigWord, 0, 1), text.find('0').unwrap());
        assert_eq!(target(Motion::BackBigWord, second, 2), 0);
        assert_eq!(target(Motion::ParagraphForward, 0, 1), separator);
        assert_eq!(target(Motion::ParagraphForward, 0, 2), second + 4);
        assert_eq!(target(Motion::ParagraphBack, text.len(), 2), second - 2);
        assert_eq!(target(Motion::ParagraphForward, 0, usize::MAX), text.len());
        assert_eq!(&text[word_object(text, 0, true, true, 1)], "α=5.0   ");
        assert_eq!(
            &text[word_object(text, separator - 3, false, true, 1)],
            "   e\u{301}lan"
        );
        assert!(word_object(text, separator, false, true, 1).is_empty());
    }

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
