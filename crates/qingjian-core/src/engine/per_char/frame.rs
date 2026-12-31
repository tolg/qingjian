//! 候选和按键共用的逐字快照。界面保留它，即使后台又查了一次也按眼前的候选选字。

use std::sync::Arc;

use super::choice::Choice;
use crate::Candidate;

#[derive(Debug, Clone)]
pub struct PerCharFrame {
    /// 活动音节，从零开始。
    pub active: usize,

    /// 已打开的各段，包含末尾空段。
    pub codes: Vec<String>,

    /// 每个音节固定的原字，长度为总音节数。
    pub locks: Vec<Option<char>>,

    /// 每个音节在原始按键中的结束位置。
    pub key_ends: Vec<usize>,

    pub error: Option<usize>,

    pub at_end: bool,

    pub(super) pointed: bool,

    /// 仅在整句无匹配时使用的逐位显示文字，不能据此选词或跳过空位。
    pub(super) fallback: Vec<String>,

    pub(super) revision: Arc<()>,

    pub(super) choices: Arc<[Choice]>,
}

impl PerCharFrame {
    pub fn has_sentence(&self) -> bool {
        self.choices.first().is_some_and(|c| !c.replace)
    }

    /// 对应候选是否只改当前字，不上屏。
    pub fn replaces(&self, candidate: &Candidate) -> bool {
        self.choice(candidate).is_some_and(|c| c.replace)
    }

    pub(super) fn choice(&self, candidate: &Candidate) -> Option<&Choice> {
        self.choices.iter().find(|c| {
            c.display == candidate.text
                && c.syllables == candidate.syllables
                && c.kind == candidate.kind
        })
    }
}
