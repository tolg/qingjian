//! 两端自绘窗口与 CLI 截图共用的逐字补形说明，动作由 Core 判定。

use qingjian_core::{Candidate, MarkedKind, MarkedSegment, PerCharFrame, Query};

use crate::i18n::tr;
use crate::i18n::tr_args;

pub fn action(frame: &PerCharFrame, candidate: &Candidate) -> Option<String> {
    if !frame.replaces(candidate) {
        return None;
    }
    let mut label = tr_args("per_char.replace", &[("n", &(frame.active + 1))]);
    if let Some(code) = &candidate.aux_code {
        label.push(' ');
        label.push_str(code);
    }
    Some(label)
}

/// 只显示行内拼音时，窗口仍保留补形位置与状态，不重复画拼音。
pub fn window(
    query: &Query,
    tones: Option<&[String]>,
    show_pinyin: bool,
) -> (Vec<MarkedSegment>, usize) {
    let (mut segments, mut cursor) = query.window_segments(tones);
    if let Some(frame) = &query.per_char {
        if !show_pinyin {
            let omit = segments.len().saturating_sub(frame.locks.len() + 1);
            for part in segments.drain(..omit) {
                cursor = cursor.saturating_sub(part.text.chars().count());
            }
        }
        if let Some(i) = frame.error {
            let msg = tr_args("per_char.miss", &[("n", &(i + 1))]);
            segments.push(MarkedSegment::new(format!("  {msg}"), MarkedKind::Rest));
        } else if frame.at_end {
            segments.push(MarkedSegment::new(
                format!("  {}", tr("per_char.last")),
                MarkedKind::Rest,
            ));
        }
    }
    (segments, cursor)
}
