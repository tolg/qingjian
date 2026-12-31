//! 行内点字。将 Core 的字符位置映射为 IMK 使用的 UTF-16 范围。

use objc2_foundation::{NSNotFound, NSPoint, NSRange, NSRect};
use qingjian_core::{PerCharFrame, Query};

pub(super) struct Targets {
    pub frame: PerCharFrame,

    len: usize,

    /// 每个目标的行内 UTF-16 范围、音节下标。
    glyphs: Vec<(NSRange, usize)>,
}

impl Targets {
    pub fn new(q: &Query, app: Option<&str>) -> Option<Self> {
        let frame = q.per_char.as_ref()?;
        let text = q.marked_text();
        let guard = crate::host::preedit::needs_caret_guard(q, app).then(|| q.marked_cursor());
        let mut positions = q.per_char_targets().into_iter().peekable();
        let mut len = 0;
        let mut glyphs = Vec::new();
        for (index, ch) in text.chars().enumerate() {
            // 零宽连接符只占宿主的一个 UTF-16 单元，Core 的目标下标不含它。
            if guard == Some(index) && ch == ']' {
                len += 1;
            }
            if let Some((_, slot)) = positions.next_if(|&(i, _)| i == index) {
                glyphs.push((NSRange::new(len, ch.len_utf16()), slot));
            }
            len += ch.len_utf16();
        }
        (!glyphs.is_empty()).then(|| Self {
            frame: frame.clone(),
            len,
            glyphs,
        })
    }

    pub fn valid(&self, marked: NSRange) -> bool {
        marked.location != NSNotFound as usize && marked.length == self.len
    }

    pub fn at_index(&self, marked: NSRange, index: usize) -> Option<usize> {
        if !self.valid(marked) {
            return None;
        }
        let offset = index.checked_sub(marked.location)?;
        self.glyphs
            .iter()
            .find_map(|(r, i)| r.contains(offset).then_some(*i))
    }

    /// 横排文本按行从上到下、同行从左到右。在宿主给出的行高矩形间二分。
    pub fn hit(&self, point: NSPoint, caret: impl Fn(usize) -> NSRect) -> Option<(usize, NSRect)> {
        let mut lo = 0;
        let mut hi = self.glyphs.len();
        let mut previous = None;
        while lo < hi {
            let mid = (lo + hi) / 2;
            let (range, slot) = self.glyphs[mid];
            let mut r = caret(range.location);
            if r.size.height <= 0.0 {
                return None;
            }
            if point.y < r.min().y {
                lo = mid + 1;
                previous = None;
            } else if point.y >= r.max().y || point.x < r.origin.x {
                hi = mid;
            } else {
                let end = caret(range.location + range.length);
                if end.size.height > 0.0 && (r.origin.y - end.origin.y).abs() <= 1.0 {
                    r.size.width = end.origin.x - r.origin.x;
                } else {
                    // AppKit 常不给末字之后的矩形，换行处则返回下一行开头。
                    // 借相同行高的相邻汉字实测宽度，不用窗口字体或屏幕缩放猜。
                    r.size.width = previous.or_else(|| {
                        let (prior, _) = self.glyphs.get(mid.checked_sub(1)?)?;
                        let start = caret(prior.location);
                        let after = caret(prior.location + prior.length);
                        measured_width(start, after, r.size.height)
                    })?;
                }
                if !(2.0..=r.size.height * 2.0).contains(&r.size.width) {
                    return None;
                }
                if point.x < r.max().x {
                    return Some((slot, r));
                }
                previous = Some(r.size.width);
                lo = mid + 1;
            }
        }
        None
    }
}

fn measured_width(start: NSRect, end: NSRect, height: f64) -> Option<f64> {
    (start.size.height > 0.0
        && end.size.height > 0.0
        && (start.origin.y - end.origin.y).abs() <= 1.0
        && (start.size.height - height).abs() <= 1.0)
        .then_some(end.origin.x - start.origin.x)
}

#[cfg(test)]
mod tests {
    use super::Targets;
    use objc2_foundation::{NSNotFound, NSPoint, NSRange, NSRect, NSSize};
    use qingjian_core::{AuxCodeMode, Engine, ShuangpinScheme};
    use qingjian_dictionary::{AuxCodeTable, Dictionary};
    use std::sync::Arc;

    fn query() -> qingjian_core::Query {
        let mut e = Engine::new(Dictionary::parse("带选字\tdai xuan zi\t800\n").unwrap())
            .with_aux_codes(vec![Arc::new(AuxCodeTable::parse("字\tzi\n").unwrap())]);
        e.set_shuangpin(Some(ShuangpinScheme::Xiaohe));
        e.set_shuangpin_raw_preedit(true);
        e.set_aux_enabled(true);
        e.set_aux_mode(AuxCodeMode::TriggerPerChar);
        for key in "ddxrzi".chars() {
            e.push(key);
        }
        assert!(e.handle_aux_key(';', None, None));
        let mut q = e.query().unwrap();
        q.held = "🧪".to_owned();
        assert_eq!(q.marked_text(), "🧪ddxrzi  1/3 带[] 选 字");
        q
    }

    fn targets() -> Targets {
        Targets::new(&query(), None).unwrap()
    }

    #[test]
    fn codex_caret_and_clicks_share_the_same_inline_offsets() {
        let q = query();
        let app = Some("com.openai.codex");
        let (text, cursor) = crate::host::preedit::inline_marked(&q, app);
        assert_eq!(
            text.chars().skip(cursor).take(2).collect::<String>(),
            "\u{2060}]"
        );
        assert_eq!(text.replace('\u{2060}', ""), q.marked_text());
        let t = Targets::new(&q, app).unwrap();
        let marked = NSRange::new(57, text.encode_utf16().count());
        for (slot, han) in ["带", "选", "字"].iter().enumerate() {
            let index = text[..text.find(han).unwrap()].encode_utf16().count();
            assert_eq!(t.at_index(marked, 57 + index), Some(slot));
        }
        assert_eq!(
            crate::host::preedit::inline_marked(&q, Some("com.apple.TextEdit")).0,
            q.marked_text()
        );
    }

    #[test]
    fn document_indices_use_utf16_and_skip_text_outside_the_characters() {
        let t = targets();
        let marked = NSRange::new(57, 21);
        let hits: Vec<_> = (0..85)
            .filter_map(|i| t.at_index(marked, i).map(|slot| (i, slot)))
            .collect();
        assert_eq!(hits, [(71, 0), (75, 1), (77, 2)]);
        assert_eq!(t.at_index(NSRange::new(NSNotFound as usize, 21), 77), None);
        assert_eq!(t.at_index(NSRange::new(57, 20), 77), None);
    }

    #[test]
    fn last_character_with_no_trailing_caret_uses_measured_width() {
        let t = targets();
        let caret = |i| match i {
            18 => NSRect::new(NSPoint::new(350.0, 329.0), NSSize::new(1.0, 26.0)),
            19 => NSRect::new(NSPoint::new(371.0, 329.0), NSSize::new(1.0, 26.0)),
            20 => NSRect::new(NSPoint::new(376.0, 329.0), NSSize::new(1.0, 26.0)),
            _ => NSRect::ZERO,
        };
        assert_eq!(t.hit(NSPoint::new(385.0, 342.0), caret).unwrap().0, 2);
        assert!(t.hit(NSPoint::new(398.0, 342.0), caret).is_none());
    }

    #[test]
    fn wrapped_text_uses_real_caret_edges_and_rejects_missing_positions() {
        let t = targets();
        let caret = |i: usize| {
            let (x, y) = if i < 18 {
                (210.0 + (i - 14) as f64 * 17.0, 260.0)
            } else {
                (10.0 + (i - 18) as f64 * 17.0, 235.0)
            };
            NSRect::new(NSPoint::new(x, y), NSSize::new(1.0, 23.0))
        };
        for (x, y, index) in [(218.0, 265.0, 0), (13.0, 242.0, 1), (60.0, 248.0, 2)] {
            assert_eq!(t.hit(NSPoint::new(x, y), caret).unwrap().0, index);
        }
        assert!(t.hit(NSPoint::new(32.0, 240.0), caret).is_none());
        assert!(t.hit(NSPoint::new(500.0, 120.0), caret).is_none());
        assert!(t.hit(NSPoint::new(30.0, 240.0), |_| caret(18)).is_none());
    }
}
