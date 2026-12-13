//! Related notes: notes that share rare words and tags with the open one but aren't linked
//! yet, so the knowledge map can grow from suggestions.

use focusflow_domain::Note;
use std::collections::{HashMap, HashSet};

const STOP: [&str; 60] = [
    "the", "and", "for", "with", "that", "this", "from", "are", "was", "were", "but", "not", "you",
    "your", "can", "has", "have", "had", "its", "into", "than", "then", "them", "they", "their",
    "there", "which", "when", "what", "where", "who", "how", "why", "all", "any", "each", "one",
    "two", "use", "used", "using", "also", "more", "most", "some", "such", "only", "very", "will",
    "would", "should", "could", "may", "might", "our", "out", "about", "over", "under", "see",
];

fn words(text: &str) -> HashMap<String, f32> {
    let mut counts: HashMap<String, f32> = HashMap::new();
    for word in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= 3 && !word.chars().all(|c| c.is_ascii_digit()))
    {
        let word = word.to_lowercase();
        if !STOP.contains(&word.as_str()) {
            *counts.entry(word).or_default() += 1.;
        }
    }
    counts
}

pub struct Suggestion {
    pub id: i64,
    pub title: String,
    /// Shared tags and the strongest shared words, for the "why".
    pub reason: String,
}

/// Up to `limit` unlinked notes most similar to note `id`.
pub fn related(notes: &[Note], id: i64, limit: usize) -> Vec<Suggestion> {
    let Some(current) = notes.iter().find(|note| note.id == id) else {
        return Vec::new();
    };
    let vectors: Vec<HashMap<String, f32>> = notes
        .iter()
        .map(|note| {
            let content: String = note.content.chars().take(20_000).collect();
            // The title counts twice: it names the topic.
            words(&format!("{0} {0} {content}", note.title))
        })
        .collect();
    let mut document_frequency: HashMap<&str, f32> = HashMap::new();
    for vector in &vectors {
        for word in vector.keys() {
            *document_frequency.entry(word.as_str()).or_default() += 1.;
        }
    }
    let total = notes.len() as f32;
    let weigh = |vector: &HashMap<String, f32>| -> HashMap<String, f32> {
        vector
            .iter()
            .map(|(word, count)| {
                let idf = (total / document_frequency[word.as_str()]).ln();
                (word.clone(), (1. + count.ln()) * idf)
            })
            .filter(|(_, weight)| *weight > 0.)
            .collect()
    };
    let norm = |vector: &HashMap<String, f32>| vector.values().map(|w| w * w).sum::<f32>().sqrt();
    let index = notes
        .iter()
        .position(|note| note.id == id)
        .unwrap_or_default();
    let mine = weigh(&vectors[index]);
    let my_norm = norm(&mine);
    let content = current.content.to_lowercase();
    let my_tags: HashSet<String> = current.tag_list().map(str::to_lowercase).collect();
    let mut scored: Vec<(f32, Suggestion)> = Vec::new();
    for (note, vector) in notes.iter().zip(&vectors) {
        let title = note.title.to_lowercase();
        if note.id == id
            || title.trim().is_empty()
            || content.contains(&format!("[[{title}]]"))
            || content.contains(&format!("[[{title}|"))
        {
            continue;
        }
        let theirs = weigh(vector);
        let mut shared: Vec<(&String, f32)> = mine
            .iter()
            .filter_map(|(word, weight)| theirs.get(word).map(|other| (word, weight * other)))
            .collect();
        let dot: f32 = shared.iter().map(|(_, product)| product).sum();
        let denominator = my_norm * norm(&theirs);
        let text_score = if denominator > 0. {
            dot / denominator
        } else {
            0.
        };
        let tags: Vec<&str> = note
            .tag_list()
            .filter(|tag| my_tags.contains(&tag.to_lowercase()))
            .collect();
        let score = text_score + 0.15 * tags.len() as f32;
        if score < 0.08 {
            continue;
        }
        shared.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut reasons: Vec<String> = tags.iter().map(|tag| format!("#{tag}")).collect();
        reasons.extend(shared.iter().take(3).map(|(word, _)| format!("“{word}”")));
        scored.push((
            score,
            Suggestion {
                id: note.id,
                title: note.title.clone(),
                reason: format!("Shares {}", reasons.join(", ")),
            },
        ));
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    scored.into_iter().take(limit).map(|(_, s)| s).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
