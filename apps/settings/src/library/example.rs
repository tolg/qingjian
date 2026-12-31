//! 逐字补形示例只在码表、布局或触发键改变时生成，清单重扫时一并失效。

use std::sync::Arc;

use qingjian_core::{ExampleError, per_char_example};
use qingjian_dictionary::AuxCodeLookup;
use qingjian_platform::{Config, Scheme, code_tables::AuxCodeSources};

use super::{Kind, Library, bundled_schemes, custom_dir};
use crate::i18n::{tr, tr_args};

impl Library {
    pub fn per_char_hint(&self, config: &Config) -> String {
        let general = &config.general;
        let key = general.aux_code_key();
        let usage = tr_args("input.per_char_usage", &[("key", &key)]);
        let Some(current) = self.aux_choices(config).current else {
            return tr("input.per_char_unavailable").to_owned();
        };
        let custom = general
            .custom_shuangpin()
            .and_then(|id| self.shuangpin_schemes.iter().find(|s| s.id == id));
        let (name, layout) = match general.scheme() {
            Scheme::Pinyin => (Scheme::Pinyin.label(), None),
            Scheme::Shuangpin(s) => (general.scheme().label(), Some(s.layout())),
            Scheme::Custom if let Some(s) = custom => (s.label.as_str(), Some(s.layout.as_ref())),
            _ => return format!("{usage}\n{}", tr("input.per_char_reading")),
        };
        let id = (current.stem.clone(), general.scheme.clone(), key);
        let mut cache = self.example.borrow_mut();
        if let Some((cached, hint)) = cache.as_ref()
            && *cached == id
        {
            return hint.clone();
        }
        let sources = AuxCodeSources {
            bundled_codes: Kind::CodeTable.bundled_dir(),
            user_codes: Kind::CodeTable.user_dir(),
            bundled_schemes: bundled_schemes(),
            user_dir: custom_dir(),
        };
        let Some(table) = sources
            .load_named(&current.stem)
            .filter(|t| t.supports_per_char())
        else {
            return tr("input.per_char_unavailable").to_owned();
        };
        let example = match per_char_example("shi", "施氏食狮史", layout, key, &[Arc::new(table)])
        {
            Ok(keys) => tr_args(
                "input.per_char_example",
                &[
                    ("layout", &name),
                    ("scheme", &current.name),
                    ("keys", &keys),
                ],
            ),
            Err(ExampleError::MissingCode(ch)) => tr_args(
                "input.per_char_missing",
                &[("ch", &ch), ("scheme", &current.name)],
            ),
            Err(ExampleError::MissingReading) => tr("input.per_char_reading").to_owned(),
        };
        let hint = format!("{usage}\n{example}");
        *cache = Some((id, hint.clone()));
        hint
    }
}
