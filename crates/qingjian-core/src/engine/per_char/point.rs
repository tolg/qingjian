//! 在应用输入框的预编辑文字上定位汉字。位置用字符下标，平台负责把宿主坐标换成下标。

use std::sync::Arc;

use super::PerCharFrame;
use crate::{Engine, Query, sentence};

impl Query {
    /// 返回「行内字符下标、对应的音节下标」。候选窗的带调拼音和裁剪结果不能用于行内定位。
    pub fn per_char_targets(&self) -> Vec<(usize, usize)> {
        let Some(frame) = &self.per_char else {
            return Vec::new();
        };
        let (segments, _) = self.input_segments();
        // 逐字段排在行末，每个音节独占一段。按实际显示段计数，涵盖暂存词和原始双拼键。
        let (prefix, slots) = segments.split_at(segments.len() - frame.locks.len());
        let mut offset: usize = prefix.iter().map(|s| s.text.chars().count()).sum();
        let mut targets = Vec::with_capacity(slots.len());
        for (i, slot) in slots.iter().enumerate() {
            for ch in slot.text.chars() {
                if sentence::is_han(ch) {
                    targets.push((offset, i));
                }
                offset += 1;
            }
        }
        targets
    }
}

impl Engine {
    /// 点中未上屏的字。以眼前整句固定其他位置，已有的码和手选字保留，输码时才解锁。
    pub fn focus_per_char(&mut self, frame: &PerCharFrame, position: usize) -> bool {
        let Some(s) = &mut self.per_char else {
            return false;
        };
        if !Arc::ptr_eq(&s.revision, &frame.revision) || position >= s.locks.len() {
            return false;
        }
        if let Some(lead) = frame.choices.first().filter(|c| !c.replace) {
            for (i, (ch, reading)) in lead.original.chars().zip(&lead.syllables).enumerate() {
                if i != position && s.locks[i].is_none() {
                    s.locks[i] = Some((ch, reading.clone()));
                }
            }
        }
        if position >= s.codes.len() {
            s.codes.resize_with(position + 1, String::new);
        }
        s.pointed = true;
        s.move_to(position);
        true
    }
}
