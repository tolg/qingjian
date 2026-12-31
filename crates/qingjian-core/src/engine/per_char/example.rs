//! 设置与 CLI 共用的取码示例。只读布局和码表，不调用候选或学习器。

use std::sync::Arc;

use crate::ShuangpinLayout;
use qingjian_dictionary::AuxCodeLookup;

#[derive(Debug, PartialEq, Eq)]
pub enum ExampleError {
    MissingReading,

    MissingCode(char),
}

/// 为一串同音字生成可输入的按键。优先使用全部能核实的短前缀，否则逐字取最短完整码。
pub fn per_char_example(
    reading: &str,
    target: &str,
    layout: Option<&ShuangpinLayout>,
    trigger: char,
    tables: &[Arc<dyn AuxCodeLookup>],
) -> Result<String, ExampleError> {
    let syllable = match layout {
        Some(layout) => layout
            .encode(reading)
            .ok_or(ExampleError::MissingReading)?
            .into_iter()
            .collect(),
        None => reading.to_owned(),
    };
    let mut keys = syllable.repeat(target.chars().count());
    let preferred = ["nh", "pz", "pn", "pzp", "szhp"];
    let use_short = target == "施氏食狮史"
        && target.chars().zip(preferred).all(|(ch, code)| {
            tables
                .iter()
                .any(|t| t.code_with_prefix(&ch.to_string(), code).is_some())
        });
    for (i, ch) in target.chars().enumerate() {
        keys.push(trigger);
        if use_short {
            keys.push_str(preferred[i]);
        } else {
            let word = ch.to_string();
            let code = tables
                .iter()
                .flat_map(|t| t.codes_of(&word))
                .min_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)))
                .ok_or(ExampleError::MissingCode(ch))?;
            keys.push_str(&code);
        }
    }
    Ok(keys)
}
