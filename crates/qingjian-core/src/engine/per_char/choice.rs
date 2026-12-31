//! 保留每个候选的简体原字、实际读音和搜索路径，上屏时不再反查无约束词图。

use crate::{CandidateKind, sentence::SentenceWord};

#[derive(Debug, Clone)]
pub(super) struct Choice {
    pub original: String,

    pub display: String,

    pub kind: CandidateKind,

    pub syllables: Vec<String>,

    pub words: Vec<SentenceWord>,

    pub replace: bool,
}

impl Choice {
    pub fn at(&self, position: usize) -> Option<(char, String)> {
        let i = if self.replace { 0 } else { position };
        Some((
            self.original.chars().nth(i)?,
            self.syllables.get(i)?.clone(),
        ))
    }
}
