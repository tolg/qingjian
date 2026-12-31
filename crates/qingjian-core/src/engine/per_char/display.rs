//! 逐字补形的显示段。音码保持在前，活动位置独立成段，光标紧跟正在编辑的前缀。

use super::PerCharFrame;
use crate::{MarkedKind, MarkedSegment};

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
            let ch = lead
                .as_mut()
                .and_then(Iterator::next)
                .or(self.locks[i])
                .unwrap_or('□');
            let mark = if self.error == Some(i) { "!" } else { "" };
            let space = if i == 0 { "" } else { " " };
            let mut label = format!("{space}{ch}{mark}");
            if let Some(code) = self.codes.get(i) {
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
