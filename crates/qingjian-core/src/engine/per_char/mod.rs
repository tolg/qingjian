//! 引导键逐字补形。按键只接受当前修订的显示帧，回放没有窗口时同步取首选。

mod align;
mod choice;
mod display;
mod example;
mod frame;
pub use example::{ExampleError, per_char_example};
mod search;
mod session;

use std::sync::Arc;

pub use frame::PerCharFrame;
pub(super) use session::Session;

use crate::{AuxCodeMode, Candidate, Engine, Query, sentence::SentenceWord};

impl Engine {
    /// 布局取走候选后，逐字入口仍需核对用户眼前的切分和首选。
    pub fn take_display_candidates(&self, query: &mut Query) -> Vec<Candidate> {
        let items = std::mem::take(&mut query.candidates.items);
        if self.aux_enabled && self.aux_mode == AuxCodeMode::TriggerPerChar && !self.in_aux() {
            query.candidates.items.extend(items.iter().take(8).cloned());
        }
        items
    }

    pub fn in_per_char(&self) -> bool {
        self.per_char.is_some()
    }

    /// 触发键、重复触发和码字母的共用入口。仅在用户明确移过高亮时传入高亮项。
    pub fn handle_aux_key(
        &mut self,
        key: char,
        displayed: Option<&Query>,
        selected: Option<&Candidate>,
    ) -> bool {
        if key.is_ascii_lowercase() {
            return self.push_aux_code(key);
        }
        if key != self.aux_code_key {
            return false;
        }
        if self.aux_code.is_some() {
            return true;
        }
        if !self.in_per_char() && !self.aux_trigger(key) {
            return false;
        }
        if self.aux_mode != AuxCodeMode::TriggerPerChar {
            self.enter_aux();
            return true;
        }
        if displayed.is_none()
            && selected.is_none()
            && let Some(s) = &mut self.per_char
            && !s.codes[s.active].is_empty()
        {
            s.advance();
            return true;
        }
        let queried;
        let q = if let Some(q) = displayed {
            q
        } else {
            queried = self.query().ok();
            let Some(q) = queried.as_ref() else {
                return self.in_per_char();
            };
            q
        };
        let Some(s) = &mut self.per_char else {
            let Some(session) = self.per_char_session(q) else {
                return false;
            };
            self.cancel_composition_prediction();
            self.invalidate_choice_snapshot();
            self.per_char = Some(Box::new(session));
            return true;
        };
        let Some(frame) = q
            .per_char
            .as_ref()
            .filter(|f| Arc::ptr_eq(&f.revision, &s.revision))
        else {
            return true;
        };
        if s.active + 1 == s.locks.len() {
            s.advance();
            return true;
        }
        let chosen = match selected {
            Some(c) => frame.choice(c).filter(|c| !c.replace),
            None => frame.choices.first().filter(|c| !c.replace),
        };
        if selected.is_some() || s.codes[s.active].is_empty() {
            let Some(lock) = chosen.and_then(|c| c.at(s.active)) else {
                return true;
            };
            if s.locks[s.active].is_none() || selected.is_some() {
                s.locks[s.active] = Some(lock);
                s.manual[s.active] = selected.is_some();
            }
        }
        s.advance();
        true
    }

    /// 数字、鼠标与快捷键都要核对显示帧，拒绝上一轮查询的同名候选。
    pub fn commit_presented(&mut self, query: Option<&Query>, candidate: &Candidate) -> String {
        match (&mut self.per_char, query.and_then(|q| q.per_char.as_ref())) {
            (Some(s), Some(f)) if Arc::ptr_eq(&s.revision, &f.revision) => {
                *s.last.get_mut() = Some(f.clone());
            }
            (None, None) => {}
            _ => return String::new(),
        }
        self.commit(candidate)
    }

    /// 无整句时禁止标点和空格回退成原文，选字操作只能用明确的选词键。
    pub fn per_char_blocks_commit(&self, candidate: Option<&Candidate>) -> bool {
        self.per_char.as_ref().is_some_and(|s| {
            let last = s.last.borrow();
            !last.as_ref().is_some_and(|f| {
                f.has_sentence()
                    && candidate.is_none_or(|c| f.choice(c).is_some_and(|choice| !choice.replace))
            })
        })
    }

    /// 选中字或过期候选都不应进入真正的上屏流程。
    pub(super) fn intercept_per_char(&mut self, candidate: &Candidate) -> bool {
        let Some(s) = &mut self.per_char else {
            return false;
        };
        let Some(choice) = s.last.get_mut().as_ref().and_then(|f| f.choice(candidate)) else {
            return true;
        };
        if !choice.replace {
            return false;
        }
        s.locks[s.active] = choice.at(s.active);
        s.manual[s.active] = true;
        s.advance();
        true
    }

    pub(super) fn invalidate_per_char_frame(&mut self) {
        if let Some(s) = &mut self.per_char {
            s.initial.clear();
            s.changed();
        }
    }

    pub(super) fn per_char_original(&self, candidate: &Candidate) -> Option<String> {
        let last = self.per_char.as_ref()?.last.borrow();
        Some(last.as_ref()?.choice(candidate)?.original.clone())
    }

    pub(super) fn per_char_words(&self, candidate: &Candidate) -> Option<Vec<SentenceWord>> {
        let s = self.per_char.as_ref()?;
        let last = s.last.borrow();
        let choice = last.as_ref()?.choices.iter().find(|c| {
            c.original == candidate.text
                && c.syllables == candidate.syllables
                && !c.words.is_empty()
        })?;
        Some(choice.words.clone())
    }

    pub(super) fn per_char_backspace(&mut self) -> bool {
        let Some(s) = &mut self.per_char else {
            return false;
        };
        if s.backspace(self.aux_keep_empty) {
            self.clear_aux();
        }
        true
    }

    pub(super) fn move_per_char(&mut self, step: isize) -> bool {
        let Some(s) = &mut self.per_char else {
            return false;
        };
        s.move_to(s.active.saturating_add_signed(step));
        true
    }
}
