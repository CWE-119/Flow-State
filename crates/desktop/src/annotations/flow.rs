//! Keeps ink beside the text it was drawn on.
//!
//! A layer remembers which blocks of text were where when it was last changed. When the note
//! is edited, a section folds or lines wrap differently, every mark moves with its block.
use serde_json::{Value, json};
use std::collections::HashMap;

/// A block of text on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    /// Tells it apart from the others.
    pub print: u32,
    /// Distance below the top of the text.
    pub top: f32,
    /// Inside a folded section, so it isn't on the page and `top` says nothing.
    pub folded: bool,
}

/// Every block from the top of the page down, as it was when the ink was last changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flow {
    blocks: Vec<(u32, f32)>,
}

/// Where ink goes that was drawn on one block.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Move {
    pub by: f32,
    /// Its section is folded, so the ink is out of sight as well.
    pub hidden: bool,
}

impl Flow {
    pub fn from_json(value: &Value) -> Self {
        let mut last = f32::NEG_INFINITY;
        let blocks = value
            .as_array()
            .into_iter()
            .flatten()
            .take(20_000)
            .filter_map(|pair| {
                let print = u32::try_from(pair[0].as_u64()?).ok()?;
                let top = pair[1].as_f64()? as f32;
                Some((print, top))
            })
            // Out of order means damaged, and a wrong place is worse than an old one.
            .take_while(|(_, top)| top.is_finite() && *top >= std::mem::replace(&mut last, *top))
            .collect();
        Self { blocks }
    }

    pub fn to_json(&self) -> Value {
        self.blocks
            .iter()
            .map(|(print, top)| json!([print, (f64::from(*top) * 10.).round() / 10.]))
            .collect()
    }

    pub fn of(page: &[Block]) -> Self {
        Self {
            blocks: page.iter().map(|block| (block.print, block.top)).collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// How far each remembered block has moved.
    pub fn moves(&self, page: &[Block]) -> Moves {
        if self.blocks.is_empty() || page.is_empty() {
            return Moves::default();
        }
        let known: Vec<(usize, Move)> = align(&self.blocks, page)
            .into_iter()
            .enumerate()
            .filter_map(|(index, found)| {
                let now = page[found?];
                let step = Move {
                    by: now.top - self.blocks[index].1,
                    hidden: now.folded,
                };
                Some((index, step))
            })
            .collect();
        // A block that was deleted leaves its ink with the nearest one that is still there.
        let steps = (0..self.blocks.len())
            .map(|index| {
                let after = known.partition_point(|(other, _)| *other <= index);
                after
                    .checked_sub(1)
                    .and_then(|at| known.get(at))
                    .or(known.get(after))
                    .map_or(Move::default(), |(_, step)| *step)
            })
            .collect();
        Moves {
            tops: self.blocks.iter().map(|(_, top)| *top).collect(),
            steps,
        }
    }
}

/// Looks up how far a point of the remembered page has moved.
#[derive(Clone, Debug, Default)]
pub struct Moves {
    tops: Vec<f32>,
    steps: Vec<Move>,
}

impl Moves {
    pub fn at(&self, y: f32) -> Move {
        // Ink above the first block belongs to the title, which stays where it is.
        self.tops
            .partition_point(|top| *top <= y)
            .checked_sub(1)
            .map_or(Move::default(), |index| self.steps[index])
    }

    pub fn is_still(&self) -> bool {
        self.steps
            .iter()
            .all(|step| !step.hidden && step.by.abs() < 0.5)
    }
}

/// For each old block the new block it became. Blocks that occur once on both sides anchor the
/// match; equally long gaps between anchors pair up in order, which covers rewritten blocks.
fn align(old: &[(u32, f32)], new: &[Block]) -> Vec<Option<usize>> {
    fn single(prints: impl Iterator<Item = u32>) -> HashMap<u32, Option<usize>> {
        let mut seen = HashMap::new();
        for (index, print) in prints.enumerate() {
            seen.entry(print)
                .and_modify(|place| *place = None)
                .or_insert(Some(index));
        }
        seen
    }
    let before = single(old.iter().map(|(print, _)| *print));
    let after = single(new.iter().map(|block| block.print));
    let pairs: Vec<(usize, usize)> = old
        .iter()
        .enumerate()
        .filter_map(|(index, (print, _))| {
            before.get(print).copied().flatten()?;
            Some((index, after.get(print).copied().flatten()?))
        })
        .collect();
    let mut matched = vec![None; old.len()];
    let mut from = (0, 0);
    for (to_old, to_new) in rising(&pairs).into_iter().chain([(old.len(), new.len())]) {
        if to_old - from.0 == to_new - from.1 {
            for step in 0..to_old - from.0 {
                matched[from.0 + step] = Some(from.1 + step);
            }
        } else {
            // Blocks were added or removed here. Match what stayed the same at either end.
            let same = |a: usize, b: usize| old[a].0 == new[b].print;
            let (mut a, mut b) = from;
            while a < to_old && b < to_new && same(a, b) {
                matched[a] = Some(b);
                (a, b) = (a + 1, b + 1);
            }
            let (mut c, mut d) = (to_old, to_new);
            while c > a && d > b && same(c - 1, d - 1) {
                (c, d) = (c - 1, d - 1);
                matched[c] = Some(d);
            }
        }
        if to_old < old.len() {
            matched[to_old] = Some(to_new);
        }
        from = (to_old + 1, to_new + 1);
    }
    matched
}

/// The longest run of pairs whose second halves rise too, so moved blocks don't cross.
fn rising(pairs: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut ends: Vec<usize> = Vec::new();
    let mut previous = vec![usize::MAX; pairs.len()];
    for (index, (_, new)) in pairs.iter().enumerate() {
        let place = ends.partition_point(|&end| pairs[end].1 < *new);
        if place > 0 {
            previous[index] = ends[place - 1];
        }
        if place == ends.len() {
            ends.push(index);
        } else {
            ends[place] = index;
        }
    }
    let mut run = Vec::new();
    let mut at = ends.last().copied().unwrap_or(usize::MAX);
    while let Some(pair) = pairs.get(at) {
        run.push(*pair);
        at = previous[at];
    }
    run.reverse();
    run
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(blocks: &[(u32, f32)]) -> Vec<Block> {
        blocks
            .iter()
            .map(|(print, top)| Block {
                print: *print,
                top: *top,
                folded: false,
            })
            .collect()
    }

    fn by(moves: &Moves, y: f32) -> f32 {
        let step = moves.at(y);
        assert!(!step.hidden);
        step.by
    }

    #[test]
    fn ink_follows_its_paragraph() {
        let drawn = page(&[(1, 0.), (2, 40.), (3, 100.), (4, 160.)]);
        let flow = Flow::of(&drawn);
        assert!(flow.moves(&drawn).is_still());
        // Two new paragraphs above the third block push it and everything after it down.
        let edited = page(&[
            (1, 0.),
            (2, 40.),
            (8, 100.),
            (9, 130.),
            (3, 200.),
            (4, 260.),
        ]);
        let moves = flow.moves(&edited);
        assert_eq!(by(&moves, -30.), 0.);
        assert_eq!(by(&moves, 50.), 0.);
        assert_eq!(by(&moves, 110.), 100.);
        assert_eq!(by(&moves, 9_000.), 100.);
    }

    #[test]
    fn rewritten_and_deleted_blocks() {
        let flow = Flow::of(&page(&[(1, 0.), (2, 40.), (3, 100.), (4, 160.)]));
        // The second block was rewritten and got longer.
        let rewritten = flow.moves(&page(&[(1, 0.), (7, 40.), (3, 150.), (4, 210.)]));
        assert_eq!(by(&rewritten, 45.), 0.);
        assert_eq!(by(&rewritten, 120.), 50.);
        // It was deleted; its ink stays by the block before it.
        let deleted = flow.moves(&page(&[(1, 0.), (3, 40.), (4, 100.)]));
        assert_eq!(by(&deleted, 45.), 0.);
        assert_eq!(by(&deleted, 120.), -60.);
        // The first block was deleted, so its ink goes to the next one.
        let first = flow.moves(&page(&[(2, 0.), (3, 60.), (4, 120.)]));
        assert_eq!(by(&first, 5.), -40.);
    }

    #[test]
    fn ink_in_a_folded_section_is_hidden_and_comes_back() {
        let open = page(&[(1, 0.), (2, 40.), (3, 100.), (4, 160.)]);
        let flow = Flow::of(&open);
        let mut folded = page(&[(1, 0.), (2, 40.), (3, 40.), (4, 40.)]);
        folded[1].folded = true;
        folded[2].folded = true;
        let moves = flow.moves(&folded);
        assert!(moves.at(45.).hidden && moves.at(120.).hidden);
        assert_eq!(by(&moves, 170.), -120.);
        assert!(!moves.is_still());
        assert!(flow.moves(&open).is_still());
    }

    #[test]
    fn repeated_blocks_keep_their_order() {
        let flow = Flow::of(&page(&[(5, 0.), (5, 20.), (6, 40.), (5, 60.)]));
        let moves = flow.moves(&page(&[(5, 0.), (5, 20.), (5, 40.), (6, 60.), (5, 80.)]));
        assert_eq!(by(&moves, 5.), 0.);
        assert_eq!(by(&moves, 45.), 20.);
        assert_eq!(by(&moves, 65.), 20.);
    }

    #[test]
    fn a_saved_flow_reads_back_and_damage_is_ignored() {
        let flow = Flow::of(&page(&[(1, 0.), (4_000_000_000, 40.5)]));
        assert_eq!(Flow::from_json(&flow.to_json()), flow);
        assert_eq!(Flow::from_json(&json!("no")), Flow::default());
        assert_eq!(
            Flow::from_json(&json!([[1, 50.], [2, 10.]])).blocks,
            [(1, 50.)]
        );
        assert!(Flow::default().moves(&page(&[(1, 5.)])).is_still());
    }
}
