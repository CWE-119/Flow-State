//! Related notes: notes that share rare words and tags with the open one but aren't linked
//! yet, so the knowledge map can grow from suggestions.

use flowstate_domain::Note;
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex, mpsc},
};

const STOP: [&str; 60] = [
    "the", "and", "for", "with", "that", "this", "from", "are", "was", "were", "but", "not", "you",
    "your", "can", "has", "have", "had", "its", "into", "than", "then", "them", "they", "their",
    "there", "which", "when", "what", "where", "who", "how", "why", "all", "any", "each", "one",
    "two", "use", "used", "using", "also", "more", "most", "some", "such", "only", "very", "will",
    "would", "should", "could", "may", "might", "our", "out", "about", "over", "under", "see",
];

/// How much of a note is read for its words.
const READ: usize = 20_000;
/// Words of one note that count; its rarest and most frequent ones decide the match anyway.
const SHARED: usize = 3;

#[derive(Clone)]
pub struct Suggestion {
    pub id: i64,
    pub title: String,
    /// Shared tags and the strongest shared words, for the "why".
    pub reason: String,
}

struct Entry {
    revision: i64,
    title: String,
    tags: Vec<String>,
    /// How often each word occurs, by word number.
    words: Vec<(u32, f32)>,
}

/// Which words every note uses. Reading a note is the slow part, so its words are kept until
/// its text changes.
#[derive(Default)]
struct Index {
    numbers: HashMap<String, u32>,
    names: Vec<String>,
    /// In how many notes each word occurs.
    used: Vec<f32>,
    notes: HashMap<i64, Entry>,
}

impl Index {
    fn read(&mut self, note: &Note) {
        self.forget(note.id);
        let mut end = note.content.len().min(READ);
        while !note.content.is_char_boundary(end) {
            end -= 1;
        }
        let mut counts: HashMap<u32, f32> = HashMap::new();
        let mut lower = String::new();
        // The title counts twice: it names the topic.
        for (text, weight) in [(note.title.as_str(), 2.), (&note.content[..end], 1.)] {
            for word in text.split(|c: char| !c.is_alphanumeric()) {
                if word.len() < 3
                    || word.chars().nth(2).is_none()
                    || word.bytes().all(|byte| byte.is_ascii_digit())
                {
                    continue;
                }
                lower.clear();
                lower.extend(word.chars().flat_map(char::to_lowercase));
                if STOP.contains(&lower.as_str()) {
                    continue;
                }
                let number = match self.numbers.get(&lower) {
                    Some(number) => *number,
                    None => {
                        let number = self.names.len() as u32;
                        self.names.push(lower.clone());
                        self.used.push(0.);
                        self.numbers.insert(lower.clone(), number);
                        number
                    }
                };
                *counts.entry(number).or_default() += weight;
            }
        }
        for number in counts.keys() {
            self.used[*number as usize] += 1.;
        }
        self.notes.insert(
            note.id,
            Entry {
                revision: note.revision,
                title: note.title.clone(),
                tags: note.tag_list().map(str::to_owned).collect(),
                words: counts.into_iter().collect(),
            },
        );
    }

    fn forget(&mut self, id: i64) {
        if let Some(old) = self.notes.remove(&id) {
            for (number, _) in old.words {
                self.used[number as usize] -= 1.;
            }
        }
    }

    /// Up to `limit` notes most similar to note `id` that `content`, its text, doesn't link to.
    fn similar(&self, id: i64, content: &str, limit: usize) -> Vec<Suggestion> {
        let Some(current) = self.notes.get(&id) else {
            return Vec::new();
        };
        let total = self.notes.len() as f32;
        let weigh = |(number, count): (u32, f32)| {
            (1. + count.ln()) * (total / self.used[number as usize]).ln()
        };
        let mut mine = vec![0.; self.names.len()];
        let mut my_norm = 0.;
        for word in &current.words {
            let weight = weigh(*word);
            mine[word.0 as usize] = weight;
            my_norm += weight * weight;
        }
        let content = content.to_lowercase();
        let my_tags: HashSet<String> = current.tags.iter().map(|tag| tag.to_lowercase()).collect();
        let mut scored: Vec<(f32, i64)> = Vec::new();
        for (other, entry) in &self.notes {
            if *other == id || entry.title.trim().is_empty() {
                continue;
            }
            let (mut dot, mut norm) = (0., 0.);
            for word in &entry.words {
                let weight = weigh(*word);
                norm += weight * weight;
                dot += weight * mine[word.0 as usize];
            }
            let scale = (my_norm * norm).sqrt();
            let tags = entry
                .tags
                .iter()
                .filter(|tag| my_tags.contains(&tag.to_lowercase()))
                .count();
            let score = if scale > 0. { dot / scale } else { 0. } + 0.15 * tags as f32;
            if score >= 0.08 {
                scored.push((score, *other));
            }
        }
        scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        scored
            .into_iter()
            .map(|(_, other)| (other, &self.notes[&other]))
            .filter(|(_, entry)| {
                let title = entry.title.to_lowercase();
                !content.contains(&format!("[[{title}]]"))
                    && !content.contains(&format!("[[{title}|"))
            })
            .take(limit)
            .map(|(other, entry)| {
                let mut shared: Vec<(u32, f32)> = entry
                    .words
                    .iter()
                    .map(|word| (word.0, weigh(*word) * mine[word.0 as usize]))
                    .filter(|(_, product)| *product > 0.)
                    .collect();
                shared.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
                let reasons: Vec<String> = entry
                    .tags
                    .iter()
                    .filter(|tag| my_tags.contains(&tag.to_lowercase()))
                    .map(|tag| format!("#{tag}"))
                    .chain(
                        shared
                            .iter()
                            .take(SHARED)
                            .map(|(number, _)| format!("“{}”", self.names[*number as usize])),
                    )
                    .collect();
                Suggestion {
                    id: other,
                    title: entry.title.clone(),
                    reason: format!("Shares {}", reasons.join(", ")),
                }
            })
            .collect()
    }
}

/// Finds related notes on another thread, so that opening a note never waits for it.
#[derive(Default)]
pub struct Related {
    index: Arc<Mutex<Index>>,
    /// The revisions already handed to the index.
    sent: HashMap<i64, i64>,
    asked: Option<(i64, u64)>,
    answer: Option<mpsc::Receiver<Vec<Suggestion>>>,
    /// The note the suggestions belong to.
    shown: i64,
    found: Vec<Suggestion>,
}

impl Related {
    /// What is known about note `id`. `workspace` is a number that changes with the notes.
    pub fn suggestions(
        &mut self,
        ctx: &eframe::egui::Context,
        notes: &[Note],
        id: i64,
        workspace: u64,
    ) -> &[Suggestion] {
        if let Some(found) = self.answer.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.answer = None;
            self.found = found;
            self.shown = self.asked.map_or(0, |(id, _)| id);
        }
        // One question at a time; a newer one is asked once this one is answered.
        if self.answer.is_none() && self.asked != Some((id, workspace)) {
            self.asked = Some((id, workspace));
            let changed: Vec<Note> = notes
                .iter()
                .filter(|note| self.sent.get(&note.id) != Some(&note.revision))
                .cloned()
                .collect();
            let present: HashSet<i64> = notes.iter().map(|note| note.id).collect();
            let gone: Vec<i64> = self
                .sent
                .keys()
                .filter(|id| !present.contains(id))
                .copied()
                .collect();
            for note in &changed {
                self.sent.insert(note.id, note.revision);
            }
            for id in &gone {
                self.sent.remove(id);
            }
            let content = notes
                .iter()
                .find(|note| note.id == id)
                .map(|note| note.content.clone())
                .unwrap_or_default();
            let (tx, rx) = mpsc::channel();
            self.answer = Some(rx);
            let index = self.index.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let found = {
                    let mut index = index.lock().unwrap_or_else(|poison| poison.into_inner());
                    for id in gone {
                        index.forget(id);
                    }
                    for note in &changed {
                        if index.notes.get(&note.id).map(|known| known.revision)
                            != Some(note.revision)
                        {
                            index.read(note);
                        }
                    }
                    index.similar(id, &content, 4)
                };
                let _ = tx.send(found);
                ctx.request_repaint();
            });
        }
        if self.shown == id { &self.found } else { &[] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn related(notes: &[Note], id: i64, limit: usize) -> Vec<Suggestion> {
        let mut index = Index::default();
        for note in notes {
            index.read(note);
        }
        let current = notes.iter().find(|note| note.id == id).unwrap();
        index.similar(id, &current.content, limit)
    }

    fn note(id: i64, title: &str, content: &str, tags: &str) -> Note {
        Note {
            id,
            title: title.into(),
            content: content.into(),
            tags: tags.into(),
            ..Default::default()
        }
    }

    #[test]
    fn suggests_similar_unlinked_notes_with_a_reason() {
        let notes = [
            note(
                1,
                "Thevenin",
                "Thevenin equivalent voltage source resistance network",
                "circuits",
            ),
            note(
                2,
                "Norton",
                "Norton equivalent current source resistance network",
                "circuits",
            ),
            note(3, "Baking", "Flour sugar butter oven temperature", ""),
            note(
                4,
                "Superposition",
                "Linear network sources voltage [[Thevenin]]",
                "",
            ),
        ];
        let found = related(&notes, 1, 5);
        assert_eq!(found[0].id, 2);
        assert!(found[0].reason.contains("#circuits"));
        assert!(found.iter().all(|s| s.id != 3));
        // Already linked from note 4 doesn't matter; links *from* the open note do.
        let from_four = related(&notes, 4, 5);
        assert!(from_four.iter().all(|s| s.id != 1));
    }

    #[test]
    fn a_changed_or_deleted_note_leaves_no_words_behind() {
        let mut index = Index::default();
        index.read(&note(1, "Bread", "flour water yeast", ""));
        index.read(&note(2, "Cake", "flour sugar butter", ""));
        for id in 3..9 {
            index.read(&note(id, "Motor", "stator rotor winding", ""));
        }
        assert_eq!(index.similar(1, "", 4).len(), 1);
        index.read(&note(2, "Cake", "nothing alike", ""));
        assert!(index.similar(1, "", 4).is_empty());
        index.forget(2);
        assert_eq!(index.used.iter().sum::<f32>(), 4. + 6. * 4.);
    }
}
