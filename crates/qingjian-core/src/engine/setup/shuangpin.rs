//! 双拼布局、混拼与原键显示设置。

use crate::Engine;
use crate::shuangpin::{Layout, Scheme};
use std::sync::Arc;

impl Engine {
    /// 设内置双拼方案，`None` 回到全拼。
    pub fn set_shuangpin(&mut self, scheme: Option<Scheme>) {
        self.set_shuangpin_layout(scheme.map(|scheme| Arc::new(scheme.layout().clone())));
    }

    /// 设双拼键位（内置或用户方案），`None` 回到全拼。纠错缓存按作用域记而作用域的含义变了，一并清掉。
    pub fn set_shuangpin_layout(&mut self, layout: Option<Arc<Layout>>) {
        if self.shuangpin != layout {
            self.per_char = None;
            self.forget_span_cache();
            self.chain.clear_code_words();
            self.invalidate_choice_snapshot();
        }
        self.shuangpin = layout;
        *self.correction_cache.borrow_mut() = None;
        self.mixed_readings.borrow_mut().clear();
    }

    pub fn shuangpin(&self) -> Option<&Layout> {
        self.shuangpin.as_deref()
    }
    /// 换双拼 preedit 显示形式：开着时显示原始按键（如 `ljse`），关着（缺省）展开成全拼（`lan'se`）。
    pub fn set_shuangpin_raw_preedit(&mut self, enabled: bool) {
        self.shuangpin_raw_preedit = enabled;
    }

    pub fn shuangpin_raw_preedit(&self) -> bool {
        self.shuangpin_raw_preedit
    }

    /// 换双拼候选窗口拼音行的显示形式：开着时显示原始按键，关着（缺省）展开成全拼。
    pub fn set_shuangpin_raw_window(&mut self, enabled: bool) {
        self.shuangpin_raw_window = enabled;
    }

    pub fn shuangpin_raw_window(&self) -> bool {
        self.shuangpin_raw_window
    }

    /// 双拼方案下是否同时接受全拼。开着时同一段输入里的音节可以两种打法混用（`wodemingzi`），
    /// 一边双拼一边全拼的两个人共用一份设置；关着（缺省）只有双拼一种读法。
    pub fn set_shuangpin_full_pinyin(&mut self, enabled: bool) {
        if self.shuangpin_full_pinyin != enabled {
            self.per_char = None;
        }
        self.shuangpin_full_pinyin = enabled;
        *self.correction_cache.borrow_mut() = None;
        self.mixed_readings.borrow_mut().clear();
    }

    pub fn shuangpin_full_pinyin(&self) -> bool {
        self.shuangpin_full_pinyin
    }

    /// 双拼方案下是否始终允许简拼（`[general] shuangpin_abbreviation`，#1324）：
    /// 缺省关，仅在双拼断尾或首音节无法配对时回退简拼；开着时即使输入能完整解成双拼，
    /// 也允许单键简拼与完整双拼混合切分并参与候选与整句竞争。
    pub fn set_shuangpin_abbreviation(&mut self, enabled: bool) {
        if self.shuangpin_abbreviation != enabled {
            self.per_char = None;
        }
        self.shuangpin_abbreviation = enabled;
        *self.correction_cache.borrow_mut() = None;
    }

    pub fn shuangpin_abbreviation(&self) -> bool {
        self.shuangpin_abbreviation
    }
}
