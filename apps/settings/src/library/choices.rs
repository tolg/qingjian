//! 辅码方案下拉框和当前方案。码表管理页仍显示所有码表，方便移除和切换模式。

use qingjian_platform::Config;

use super::{Entry, Library};

pub struct AuxChoices<'a> {
    /// 选择、导入和移除都只写当前模式的配置项。
    pub key: &'static str,

    pub options: Vec<&'a Entry>,

    pub current: Option<&'a Entry>,
}

impl Library {
    pub fn aux_choices(&self, config: &Config) -> AuxChoices<'_> {
        let selection = config.aux_selection();
        let mut options = self.aux_options();
        // 先按来源去重再过滤，否则可能选中被同名随包表遮住的用户表。
        options.retain(|entry| selection.accepts(entry.supports_per_char));
        let current = selection
            .candidates(options.iter().copied(), |e| &e.stem)
            .first()
            .copied();
        AuxChoices {
            key: selection.scheme_key(),
            options,
            current,
        }
    }
}
