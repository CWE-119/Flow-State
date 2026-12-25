//! Note properties (YAML-style front matter), sections for embeds, and `notes` query blocks.
//!
//! ```notes
//! table title, status, updated
//! from #circuits
//! where status != done
//! sort updated desc
//! limit 20
//! ```
use crate::Note;

/// Most rows a query block shows, so one block can't fill the page.
const MAX_ROWS: usize = 200;

/// Reads `key: value` lines between `---` fences at the start of a note. Returns the
/// properties and the byte length of the block, or nothing when it isn't front matter,
/// such as a note that opens with a divider.
pub fn front_matter(source: &str) -> (Vec<(String, String)>, usize) {
    let none = (Vec::new(), 0);
    let mut lines = source.split_inclusive('\n');
    let Some(first) = lines.next().filter(|line| line.trim_end() == "---") else {
        return none;
    };
    let mut length = first.len();
    let mut properties: Vec<(String, String)> = Vec::new();
    for line in lines {
        length += line.len();
        let text = line.trim();
        if text == "---" {
            return if properties.is_empty() {
                none
            } else {
                (properties, length)
            };
        }
        if text.is_empty() || text.starts_with('#') {
            continue;
        }
        if let Some(item) = text.strip_prefix("- ") {
            // A list written over several lines belongs to the key above it.
            let Some((_, value)) = properties.last_mut() else {
                return none;
            };
            if !value.is_empty() {
                value.push_str(", ");
            }
            value.push_str(unquote(item));
            continue;
        }
        let Some((key, value)) = text.split_once(':') else {
            return none;
        };
        let key = key.trim();
        let valid = !key.is_empty()
            && key.len() <= 60
            && key
                .chars()
                .all(|c| c.is_alphanumeric() || " _-".contains(c))
            && (value.is_empty() || value.starts_with(char::is_whitespace));
        if !valid {
            return none;
        }
        let value = value.trim();
        let value = match value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            // `[[Note]]` is a link, `[a, b]` a list.
            Some(list) if !list.starts_with('[') => list
                .split(',')
                .map(unquote)
                .filter(|item| !item.is_empty())
                .collect::<Vec<_>>()
                .join(", "),
            _ => unquote(value).to_owned(),
        };
        properties.push((key.to_owned(), value));
    }
    none
}

fn unquote(text: &str) -> &str {
    let text = text.trim();
    ['"', '\'']
        .iter()
        .find_map(|quote| {
            text.strip_prefix(*quote)
                .and_then(|rest| rest.strip_suffix(*quote))
        })
        .unwrap_or(text)
}

/// The same text with any front matter turned into blank lines of equal length, so byte
/// and line positions still match the original.
pub fn blank_front_matter(source: &str) -> std::borrow::Cow<'_, str> {
    let end = front_matter(source).1;
    if end == 0 {
        return source.into();
    }
    let mut text = String::with_capacity(source.len());
    text.extend(source[..end].bytes().map(|byte| match byte {
        b'\n' => '\n',
        _ => ' ',
    }));
    text.push_str(&source[end..]);
    text.into()
}

/// The note without its front matter.
pub fn body(source: &str) -> &str {
    &source[front_matter(source).1..]
}

/// The part of a note under one heading, or the whole note for an empty heading.
pub fn section<'a>(source: &'a str, heading: &str) -> Option<&'a str> {
    let source = body(source);
    let key = |text: &str| {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|part| !part.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
            .join("-")
    };
    let wanted = key(heading);
    if wanted.is_empty() {
        return Some(source);
    }
    let mut at = 0;
    let mut start = None;
    let mut fence: Option<&str> = None;
    for line in source.split_inclusive('\n') {
        let text = line.trim();
        if let Some(open) = fence {
            if text.starts_with(open) {
                fence = None;
            }
        } else if text.starts_with("```") || text.starts_with("~~~") {
            fence = Some(&text[..3]);
        } else {
            let level = text.bytes().take_while(|b| *b == b'#').count();
            if (1..=6).contains(&level) && text[level..].starts_with(' ') {
                match start {
                    Some((from, own)) if level <= own => return Some(source[from..at].trim_end()),
                    None if key(&text[level..]) == wanted => start = Some((at, level)),
                    _ => {}
                }
            }
        }
        at += line.len();
    }
    start.map(|(from, _)| source[from..].trim_end())
}

#[derive(Debug, Clone, PartialEq)]
pub enum View {
    Table,
    List,
    /// Columns of cards, one column for each value of a field.
    Board(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Test {
    Is,
    IsNot,
    Has,
    Less,
    More,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Query {
    pub view: View,
    pub fields: Vec<String>,
    from: Vec<String>,
    filters: Vec<(String, Test, String)>,
    sort: Option<(String, bool)>,
    limit: usize,
}

/// One matching note with a value for each field of the query.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: i64,
    pub title: String,
    pub values: Vec<String>,
    /// The board column.
    pub group: String,
}

impl Query {
    pub fn parse(source: &str) -> Result<Self, String> {
        let mut query = Self {
            view: View::Table,
            fields: Vec::new(),
            from: Vec::new(),
            filters: Vec::new(),
            sort: None,
            limit: 50,
        };
        let list = |text: &str| -> Vec<String> {
            text.split(',')
                .map(|field| field.trim().to_lowercase())
                .filter(|field| !field.is_empty() && field != "title")
                .collect()
        };
        for line in source.lines().map(str::trim) {
            if line.is_empty() || line.starts_with("//") {
                continue;
            }
            let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            let rest = rest.trim();
            match word.to_lowercase().as_str() {
                "table" => {
                    query.view = View::Table;
                    query.fields = list(rest);
                }
                "list" => {
                    query.view = View::List;
                    query.fields = list(rest);
                }
                "board" => {
                    let (group, fields) = rest.split_once(" show ").unwrap_or((rest, ""));
                    let group = group.trim().strip_prefix("by ").unwrap_or(group.trim());
                    query.view = View::Board(if group.is_empty() {
                        "stage".into()
                    } else {
                        group.trim().to_lowercase()
                    });
                    query.fields = list(fields);
                }
                "from" => query.from.extend(
                    rest.split(',')
                        .map(|part| unquote(part).to_lowercase())
                        .filter(|part| !part.is_empty()),
                ),
                "where" | "and" => {
                    let found = [
                        ("!=", Test::IsNot),
                        ("<", Test::Less),
                        (">", Test::More),
                        ("=", Test::Is),
                        (" contains ", Test::Has),
                        (" is ", Test::Is),
                    ]
                    .into_iter()
                    .find_map(|(sign, test)| {
                        rest.split_once(sign).map(|(field, value)| {
                            (
                                field.trim().to_lowercase(),
                                test,
                                unquote(value).to_lowercase(),
                            )
                        })
                    });
                    query.filters.push(found.ok_or_else(|| {
                        format!("Write the filter as “where status = done”, not “{line}”")
                    })?);
                }
                "sort" => {
                    let rest = rest.strip_prefix("by ").unwrap_or(rest);
                    let (field, order) = rest
                        .rsplit_once(char::is_whitespace)
                        .filter(|(_, order)| matches!(*order, "asc" | "desc"))
                        .unwrap_or((rest, "asc"));
                    if field.trim().is_empty() {
                        return Err("Name a field to sort by, such as “sort updated desc”".into());
                    }
                    query.sort = Some((field.trim().to_lowercase(), order == "desc"));
                }
                "limit" => {
                    query.limit = rest
                        .parse::<usize>()
                        .map_err(|_| format!("“{rest}” isn't a number of notes"))?
                        .clamp(1, MAX_ROWS);
                }
                other => {
                    return Err(format!(
                        "“{other}” isn't a query line. Use table, list, board, from, where, sort or limit"
                    ));
                }
            }
        }
        Ok(query)
    }

    /// Notes that match, in order. `folder` gives a note's folder path.
    pub fn run(&self, notes: &[Note], folder: impl Fn(&Note) -> String) -> Vec<Row> {
        struct Candidate<'a> {
            note: &'a Note,
            properties: Vec<(String, String)>,
            folder: String,
        }
        impl Candidate<'_> {
            fn value(&self, field: &str) -> String {
                if let Some((_, value)) = self
                    .properties
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case(field))
                {
                    return value.clone();
                }
                let yes = |on: bool| if on { "yes" } else { "no" }.to_owned();
                match field {
                    "title" | "name" => self.note.title.clone(),
                    "tags" | "tag" => crate::normalize_tags(&self.note.tags),
                    "stage" | "lifecycle" => self.note.stage.label().to_owned(),
                    "folder" => self.folder.clone(),
                    "updated" => self.note.updated_at.chars().take(10).collect(),
                    "viewed" => self.note.last_viewed_at.chars().take(10).collect(),
                    "pinned" => yes(self.note.pinned),
                    "important" => yes(self.note.important),
                    "words" => body(&self.note.content)
                        .split_whitespace()
                        .count()
                        .to_string(),
                    _ => String::new(),
                }
            }
        }
        let mut found: Vec<Candidate<'_>> = notes
            .iter()
            .map(|note| Candidate {
                note,
                properties: front_matter(&note.content).0,
                folder: folder(note),
            })
            .filter(|candidate| {
                let tags = candidate.value("tags").to_lowercase();
                let path = candidate.folder.to_lowercase();
                let inside = self.from.is_empty()
                    || self.from.iter().any(|from| match from.strip_prefix('#') {
                        Some(tag) => tags.split(',').any(|own| {
                            let own = own.trim().trim_start_matches('#');
                            own == tag
                                || own
                                    .strip_prefix(tag)
                                    .is_some_and(|rest| rest.starts_with('/'))
                        }),
                        None => {
                            let from = from.trim_matches('/');
                            path == from
                                || path
                                    .strip_prefix(from)
                                    .is_some_and(|rest| rest.starts_with('/'))
                        }
                    });
                inside
                    && self.filters.iter().all(|(field, test, wanted)| {
                        let value = candidate.value(field).to_lowercase();
                        match test {
                            Test::Is => {
                                value == *wanted || value.split(',').any(|v| v.trim() == wanted)
                            }
                            Test::IsNot => {
                                value != *wanted && !value.split(',').any(|v| v.trim() == wanted)
                            }
                            Test::Has => value.contains(wanted.as_str()),
                            Test::Less => !value.is_empty() && compare(&value, wanted).is_lt(),
                            Test::More => !value.is_empty() && compare(&value, wanted).is_gt(),
                        }
                    })
            })
            .collect();
        let (field, descending) = self
            .sort
            .as_ref()
            .map_or(("title", false), |(field, descending)| (field, *descending));
        found.sort_by(|a, b| {
            let (left, right) = (a.value(field), b.value(field));
            // Notes without the field come last in either order.
            let order =
                left.is_empty()
                    .cmp(&right.is_empty())
                    .then_with(|| match compare(&left, &right) {
                        order if descending => order.reverse(),
                        order => order,
                    });
            order.then_with(|| a.note.title.cmp(&b.note.title))
        });
        found.truncate(self.limit);
        found
            .iter()
            .map(|candidate| Row {
                id: candidate.note.id,
                title: candidate.note.title.clone(),
                values: self
                    .fields
                    .iter()
                    .map(|field| candidate.value(field))
                    .collect(),
                group: match &self.view {
                    View::Board(group) => candidate.value(group),
                    _ => String::new(),
                },
            })
            .collect()
    }
}

/// Numbers by size, everything else (ISO dates included) by text.
fn compare(a: &str, b: &str) -> std::cmp::Ordering {
    match (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
        (Ok(a), Ok(b)) => a.total_cmp(&b),
        _ => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: i64, title: &str, tags: &str, content: &str) -> Note {
        serde_json::from_value(serde_json::json!({
            "id": id, "title": title, "content": content, "folder_id": null, "revision": 1,
            "pinned": id == 1, "tags": tags, "updated_at": format!("2026-12-0{id}T10:00:00Z"),
        }))
        .unwrap()
    }

    #[test]
    fn front_matter_is_strict_about_what_it_takes() {
        let (properties, end) = front_matter(
            "---\nstatus: \"in progress\"\ntags: [a, 'b']\nauthors:\n  - Ada\n  - Alan\n---\nBody",
        );
        assert_eq!(
            properties,
            [
                ("status".into(), "in progress".into()),
                ("tags".into(), "a, b".into()),
                ("authors".into(), "Ada, Alan".into())
            ] as [(String, String); 3]
        );
        assert_eq!(
            end,
            "---\nstatus: \"in progress\"\ntags: [a, 'b']\nauthors:\n  - Ada\n  - Alan\n---\n"
                .len()
        );
        for plain in [
            "---\nJust a sentence.\n---\nMore",
            "---\nhttps://example.com\n---\n",
            "---\nstatus: open",
            "---\n---\n",
            "Text\n---\nkey: value\n---\n",
        ] {
            assert_eq!(front_matter(plain).1, 0, "{plain}");
        }
    }

    #[test]
    fn a_section_stops_at_the_next_heading_of_its_level() {
        let text =
            "---\na: b\n---\n# One\nfirst\n## Deep\n```\n# not a heading\n```\n# Two\nsecond";
        assert_eq!(
            section(text, "one"),
            Some("# One\nfirst\n## Deep\n```\n# not a heading\n```")
        );
        assert_eq!(section(text, "Two"), Some("# Two\nsecond"));
        assert_eq!(section(text, "Three"), None);
        assert!(section(text, "").unwrap().starts_with("# One"));
    }

    #[test]
    fn queries_filter_sort_and_group() {
        let notes = [
            note(
                1,
                "Diodes",
                "circuits, exam",
                "---\nstatus: done\nscore: 9\n---\n",
            ),
            note(
                2,
                "Op amps",
                "circuits/analog",
                "---\nstatus: open\nscore: 10\n---\n",
            ),
            note(3, "Poetry", "", "one two"),
        ];
        let titles = |source: &str| {
            Query::parse(source)
                .unwrap()
                .run(&notes, |n| {
                    if n.id == 3 { "Arts/English" } else { "" }.into()
                })
                .into_iter()
                .map(|row| row.title)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            titles("from #circuits\nsort score desc"),
            ["Op amps", "Diodes"]
        );
        assert_eq!(titles("where status != done"), ["Op amps", "Poetry"]);
        assert_eq!(titles("where tags = exam"), ["Diodes"]);
        assert_eq!(titles("from arts"), ["Poetry"]);
        assert_eq!(titles("where score > 9"), ["Op amps"]);
        assert_eq!(titles("sort updated desc\nlimit 1"), ["Poetry"]);
        let board = Query::parse("board by status show tags").unwrap();
        let rows = board.run(&notes, |_| String::new());
        assert_eq!(rows[0].group, "done");
        assert_eq!(rows[0].values, ["circuits, exam"]);
        assert!(Query::parse("where nonsense").is_err());
        assert!(Query::parse("drop everything").is_err());
    }
}
