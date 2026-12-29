# 青简 macOS 个人增强版

首个稳定版的开发基线为 qingjian-team/qingjian 的 main（93b89731，0.4.3-dev）。本仓库的 origin 指向 tolg/qingjian。

| 功能 | 来源 | 引入提交 | 合并提交 | 试用检查 |
| --- | --- | --- | --- | --- |
| 倒序导航 | [#1447](https://github.com/qingjian-team/qingjian/pull/1447) | 5ca9e83a | 7e492bdd | 在屏幕底部倒排时，Ctrl+P 与 ↑ 同向，Ctrl+N 与 ↓ 同向 |
| 组句定位 | [#1448](https://github.com/qingjian-team/qingjian/pull/1448) | 27fcc7e4 | 13f2f0d8 | 候选变少后窗口仍在上方，高亮不越界；结束组句或形码空码重起后重新定位 |
| 中英提示 | [#1450](https://github.com/qingjian-team/qingjian/pull/1450) | 17bca531 | 3487274b | 在「输入法切换」开启「切换提示跟随光标」，用 Shift 切换，检查中、英字样和主题颜色，快速输入时提示不遮挡候选 |
| 倒序布局 | fix/reversed-vertical-panel-layout | 8f3366ed | f51da721 | 开启竖排倒序后，窗口在光标上方时翻页按钮置顶，拼音在底部，点击位置正确 |

四项均由 tolg 提交。合并时保留组句的上方位置偏好，独立的切换提示按即时光标定位。窗口显示前收起提示，迟到的提示直接丢弃。

## 维护与本机试用

- main 只同步官方。给上游的改动从干净基线独立开发。
- personal-dev 逐项合并试用。同步上游前先核对已吸收的功能和实现差异。单项回退可用 git revert -m 1 加对应合并提交，并复测其余功能。
- personal 留给验证后的稳定版本。全仓测试和数日实机试用通过后再快进，保留上一份可用安装包。
- 在干净工作区运行 `apps/macos/scripts/bundle.sh --pkg`。本机试用版本由官方数字基线、tolg 修订、时间戳和提交短哈希组成。个人修订写在 `apps/macos/tolg-version`。
- 沿用官方应用标识和用户数据。安装官方包会覆盖个人版。

## macOS 稳定版

稳定版的个人修订只写数字，例如 1。用 `QINGJIAN_TARGET=universal apps/macos/scripts/bundle.sh --pkg` 打包，需安装两个架构的 Rust 标准库。检查输入法、设置和剪贴板均含 arm64 与 x86_64。

从 personal-dev 快进 personal。发布到 tolg/qingjian，使用 personal-v 前缀避开官方打包工作流。最新正式版附件中保留 releases.json 及 releases.json.sig，由 macOS 上的 qingjian-release-sign 签名并验证。私钥在仓库外单独保管。更新只提示，不自动安装。
