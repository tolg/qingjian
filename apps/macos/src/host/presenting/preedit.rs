//! 隐藏行内拼音（`preedit = "window"`）时零宽占位 marked text 的应用级控制。
//!
//! 微信 4.x 等应用在组句中看不到 marked text 会把按键再自己处理一遍（#816），缺省放零宽空格占位；
//! 但 Telegram 搜索框与苹果邮件收件人栏在空框收到空白 / 零宽占位 marked text 时会立刻触发
//! `commitComposition:` 结束组句（#1352）。对这两个应用不写占位 marked text，既不打断组句，
//! 又能真正保持「只在候选窗口显示」。

use crate::host::Host;
use qingjian_core::Query;

/// Codex 切换逐字补形目标时，行内插入点可能向右多走一个 UTF-16 单元。
/// 在插入点与右括号之间放零宽连接符，两个位置视觉重合，不引入换行机会。
/// 仅改发给宿主的预编辑串，候选、上屏和候选窗仍用原始查询。
pub(crate) fn inline_marked(q: &Query, app: Option<&str>) -> (String, usize) {
    let mut text = q.marked_text();
    let cursor = q.marked_cursor();
    if needs_caret_guard(q, app)
        && let Some((byte, ']')) = text.char_indices().nth(cursor)
    {
        text.insert(byte, '\u{2060}');
    }
    (text, cursor)
}

pub(crate) fn needs_caret_guard(q: &Query, app: Option<&str>) -> bool {
    q.per_char.is_some() && app.is_some_and(|id| id.eq_ignore_ascii_case("com.openai.codex"))
}

impl Host {
    /// 「只在候选窗口显示」时，组句中要不要给当前应用写入零宽空格占位（`HIDDEN_MARKED_TEXT`）。
    pub fn uses_hidden_marked_text(&self) -> bool {
        !self
            .engine
            .application()
            .is_some_and(rejects_hidden_marked_text)
    }
}

/// 空框收到零宽 / 空白占位 marked text 时会立刻触发 `commitComposition:` 的 macOS 应用。
fn rejects_hidden_marked_text(bundle: &str) -> bool {
    matches!(
        bundle.to_ascii_lowercase().as_str(),
        "ru.keepcoder.telegram"
            | "com.tdesktop.telegram"
            | "org.telegram.desktop"
            | "com.apple.mail"
    )
}

#[cfg(test)]
mod tests {
    use super::rejects_hidden_marked_text;

    #[test]
    fn telegram_and_mail_skip_hidden_marked_text_placeholder() {
        for bundle in [
            "ru.keepcoder.Telegram",
            "ru.keepcoder.telegram",
            "com.tdesktop.Telegram",
            "org.telegram.desktop",
            "com.apple.mail",
            "com.apple.Mail",
        ] {
            assert!(rejects_hidden_marked_text(bundle), "{bundle}");
        }
        for bundle in [
            "com.tencent.xinWeChat",
            "com.apple.TextEdit",
            "com.microsoft.VSCode",
            "",
        ] {
            assert!(!rejects_hidden_marked_text(bundle), "{bundle}");
        }
    }
}
