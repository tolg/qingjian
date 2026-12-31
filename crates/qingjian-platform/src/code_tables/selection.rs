//! 选择辅码时用到的配置。逐字模式单独记忆方案，切换模式也要触发热加载。

use qingjian_core::AuxCodeMode;

use super::{FIRST_COMPONENT, STROKE};
use crate::AuxCodeConfig;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AuxCodeSelection {
    per_char: bool,

    scheme: String,

    disabled: Vec<String>,
}

impl AuxCodeSelection {
    pub fn new(config: &AuxCodeConfig, mode: AuxCodeMode) -> Self {
        let per_char = mode == AuxCodeMode::TriggerPerChar;
        // 老配置只有 scheme，原表支持逐字补形时继续用它。
        let scheme = if per_char && !config.per_char_scheme.trim().is_empty() {
            &config.per_char_scheme
        } else {
            &config.scheme
        };
        Self {
            per_char,
            scheme: scheme.trim().to_owned(),
            disabled: config.disabled.clone(),
        }
    }

    pub fn scheme_key(&self) -> &'static str {
        if self.per_char {
            "per_char_scheme"
        } else {
            "scheme"
        }
    }

    pub fn accepts(&self, supports_per_char: bool) -> bool {
        !self.per_char || supports_per_char
    }

    /// 先试显式选择，再试未禁用的默认项。逐字模式优先回退笔画，逐个跳过不兼容或损坏的表。
    /// 普通模式沿用原来的规则，选中的表损坏时不切换到其他表。
    pub fn candidates<T>(
        &self,
        options: impl IntoIterator<Item = T>,
        id: impl Fn(&T) -> &str,
    ) -> Vec<T> {
        let mut candidates: Vec<_> = options
            .into_iter()
            .filter(|entry| {
                let name = id(entry);
                name == self.scheme
                    || (name != FIRST_COMPONENT && !self.disabled.iter().any(|d| d == name))
            })
            .collect();
        candidates.sort_by_key(|entry| {
            let name = id(entry);
            (name != self.scheme, self.per_char && name != STROKE)
        });
        if !self.per_char {
            candidates.truncate(1);
        }
        candidates
    }
}
