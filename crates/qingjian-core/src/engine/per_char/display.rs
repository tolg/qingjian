//! 逐字补形的显示段。音码保持在前，活动位置独立成段，光标紧跟正在编辑的前缀。

use super::{PerCharFrame, Session};
use crate::{Engine, MarkedKind, MarkedSegment};

impl Engine {
    /// 无匹配时只更新预编辑行。锁字优先于旧首选，尚无参考字的位置显示音节。
    pub(super) fn per_char_fallback(&self, s: &Session) -> Vec<String> {
        let previous = s.preview.as_deref().unwrap_or_default();
        let mut chars = previous.chars();
        let mut text = String::new();
        for lock in &s.locks {
            let ch = chars.next();
            if let Some(ch) = lock.as_ref().map(|(c, _)| *c).or(ch) {
                text.push(ch);
            }
        }
        if text.chars().count() == s.locks.len() {
            let converted = self.traditional.convert(&text);
            if converted.chars().count() == s.locks.len() {
                return converted.chars().map(|ch| ch.to_string()).collect();
            }
        }
        s.locks
            .iter()
            .zip(&s.segmentation.syllables)
            .map(|(lock, syllable)| match lock {
                Some((ch, _)) => self.traditional.convert(&ch.to_string()),
                None => syllable.text.clone(),
            })
            .collect()
    }
}

impl PerCharFrame {
    pub(crate) fn segments(&self) -> Vec<MarkedSegment> {
        let mut lead = self
            .choices
            .first()
            .filter(|c| !c.replace)
            .map(|c| c.display.chars());
        let n = self.locks.len();
        let mut out = vec![MarkedSegment::new(
            format!("  {}/{} ", self.active + 1, n),
            MarkedKind::Rest,
        )];
        for i in 0..n {
            let mut label = String::new();
            if i != 0 {
                label.push(' ');
            }
            if let Some(ch) = lead.as_mut().and_then(Iterator::next) {
                label.push(ch);
            } else if let Some(text) = self.fallback.get(i) {
                label.push_str(text);
            }
            if self.error == Some(i) {
                label.push('!');
            }
            if let Some(code) = self.codes.get(i)
                && (!self.pointed || i == self.active || !code.is_empty())
            {
                let skip = if self.locks[i].is_some() { "·" } else { "" };
                label.push_str(&format!("[{skip}{code}]"));
            }
            let kind = if i == self.active {
                MarkedKind::AuxCode
            } else {
                MarkedKind::Typed
            };
            out.push(MarkedSegment::new(label, kind));
        }
        out
    }

    pub(crate) fn cursor(segments: &[MarkedSegment]) -> usize {
        let mut cursor = 0;
        for segment in segments {
            cursor += segment.text.chars().count();
            if segment.kind == MarkedKind::AuxCode {
                return cursor.saturating_sub(1);
            }
        }
        cursor
    }
}
