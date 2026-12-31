//! 一次逐字补形的切分与编辑状态。槽位始终与音节一一对应，回改时只移动下标。

use std::cell::RefCell;
use std::sync::Arc;

use super::PerCharFrame;
use crate::{Candidate, Correction, Segmentation};

pub(in crate::engine) struct Session {
    pub segmentation: Segmentation,

    pub readings: Vec<Segmentation>,

    pub key_ends: Vec<usize>,

    pub tones: Vec<Option<u8>>,

    pub correction: Option<Correction>,

    pub initial: Vec<Candidate>,

    pub codes: Vec<String>,

    pub locks: Vec<Option<(char, String)>>,

    pub manual: Vec<bool>,

    pub active: usize,

    pub at_end: bool,

    /// 点字后，未填码的非活动位不逐个展开空括号。
    pub pointed: bool,

    pub revision: Arc<()>,

    /// 上次整句首选的原字。只保留文字，旧帧的候选、选择身份和路径随编辑失效。
    pub(super) preview: Option<String>,

    pub last: RefCell<Option<PerCharFrame>>,
}

impl Session {
    pub fn changed(&mut self) {
        self.revision = Arc::new(());
        if let Some(frame) = self.last.get_mut().take()
            && let Some(lead) = frame.choices.first().filter(|c| !c.replace)
        {
            self.preview = Some(lead.original.clone());
        }
        self.at_end = false;
    }

    pub fn corrected(&self) -> bool {
        self.codes.iter().any(|s| !s.is_empty()) || self.manual.contains(&true)
    }

    pub fn unlock(&mut self) {
        self.locks[self.active] = None;
        self.manual[self.active] = false;
    }

    pub fn advance(&mut self) {
        self.changed();
        if self.active + 1 == self.locks.len() {
            self.at_end = true;
        } else {
            self.active += 1;
            if self.active == self.codes.len() {
                self.codes.push(String::new());
            }
        }
    }

    pub fn move_to(&mut self, index: usize) {
        self.active = index.min(self.codes.len() - 1);
        self.changed();
    }

    pub fn backspace(&mut self, keep: bool) -> bool {
        self.changed();
        self.unlock();
        if self.codes[self.active].pop().is_some() {
            return !keep && self.active == 0 && !self.corrected();
        }
        if self.active == 0 {
            return self.codes.len() == 1 || !self.corrected();
        }
        let last = self.active + 1 == self.codes.len();
        if last {
            self.codes.pop();
        }
        self.active -= 1;
        if last {
            self.unlock();
        }
        false
    }

    pub fn suffix(&self, trigger: char) -> String {
        let mut text = String::new();
        for code in &self.codes {
            text.push(trigger);
            text.push_str(code);
        }
        text
    }
}
