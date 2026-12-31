//! 输入框里的逐字补形点击。只在当前控制器的行内预编辑期间启用。

mod panel;
mod targets;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{NSEvent, NSEventModifierFlags as Flags, NSPanel};
use objc2_foundation::{NSPoint, NSTimer};

use super::{QingjianInputController, TextClient, click, host, secure_input};
use targets::Targets;

thread_local! {
    static INLINE: RefCell<Option<Rc<Inline>>> = const { RefCell::new(None) };
}

struct Inline {
    targets: Targets,

    timer: Retained<NSTimer>,

    panel: RefCell<Option<Retained<NSPanel>>>,

    last: Cell<Option<(NSPoint, Instant)>>,
}

pub(super) fn stop() {
    if let Some(old) = INLINE.take() {
        old.timer.invalidate();
        old.hide();
    }
}

fn current() -> Option<Rc<Inline>> {
    INLINE.with_borrow(Clone::clone)
}

fn plain(flags: Flags) -> bool {
    !flags.intersects(Flags::Shift | Flags::Command | Flags::Control | Flags::Option)
}

impl Inline {
    fn hide(&self) {
        if let Some(p) = self.panel.borrow().as_ref() {
            p.orderOut(None);
        }
    }

    fn valid(&self, controller: &QingjianInputController) -> bool {
        controller.is_active() && current().is_some_and(|now| std::ptr::eq(&*now, self))
    }
}

impl QingjianInputController {
    pub(super) fn stop_inline(&self) {
        if self.is_active() {
            stop();
        }
    }

    pub(super) fn update_inline(&self, inline: bool) {
        if !self.is_active() {
            return;
        }
        stop();
        if !inline {
            return;
        }
        let Some(targets) =
            host::with(|h| Targets::new(h.session.spelling.as_ref()?, h.engine.application()))
                .flatten()
        else {
            return;
        };
        if self.in_login_window() || secure_input::enabled() {
            return;
        }
        // SAFETY: 控制器实现了 inlineHover:，在组句结束、换帧或失焦时立即注销。
        let timer = unsafe {
            NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(
                0.04,
                self,
                sel!(inlineHover:),
                None,
                true,
            )
        };
        INLINE.set(Some(Rc::new(Inline {
            targets,
            timer,
            panel: RefCell::new(None),
            last: Cell::new(None),
        })));
    }

    /// 两种 IMK 入口共用定位逻辑。读取客户端可能重入 IMK，回来后再验活动会话和帧。
    pub(super) fn point_inline(
        &self,
        client: TextClient<'_>,
        index: Option<usize>,
        point: NSPoint,
        flags: Flags,
    ) -> bool {
        let Some(state) = current() else { return false };
        if !plain(flags) || !self.is_active() || secure_input::enabled() {
            return false;
        }
        let marked = client.marked_range();
        if !state.targets.valid(marked) {
            return false;
        }
        let slot = match index {
            Some(index) => state.targets.at_index(marked, index),
            None => state
                .targets
                .hit(point, |i| client.inline_caret(i))
                .map(|(i, _)| i),
        };
        let Some(slot) = slot else { return false };
        if !state.valid(self)
            || !host::with(|h| h.engine.focus_per_char(&state.targets.frame, slot)).unwrap_or(false)
        {
            return false;
        }
        self.refresh(client);
        true
    }

    /// 部分宿主在收到鼠标按下时就会结束组句。仅在鼠标悬停于可验证的单个字上时显示点字区域。
    pub(super) fn track_inline(&self) {
        let (Some(state), Some(mtm)) = (current(), MainThreadMarker::new()) else {
            return;
        };
        if !self.is_active() {
            return;
        }
        // 按下到 mouseDown: 分发之间不能把点字区收走。
        if NSEvent::pressedMouseButtons() != 0 {
            return;
        }
        if !plain(NSEvent::modifierFlags_class()) || secure_input::enabled() {
            state.hide();
            state.last.set(None);
            return;
        }
        let point = NSEvent::mouseLocation();
        if state.last.get().is_some_and(|(p, when)| {
            p == point
                && (when.elapsed() < Duration::from_millis(350)
                    || !state.panel.borrow().as_ref().is_some_and(|p| p.isVisible()))
        }) {
            return;
        }
        state.last.set(Some((point, Instant::now())));
        let mut hit = None;
        click::with_active(|_, client| {
            if state.targets.valid(client.marked_range()) {
                hit = state.targets.hit(point, |i| client.inline_caret(i));
            }
        });
        if !state.valid(self) {
            return;
        }
        if let Some((_, rect)) = hit {
            let mut panel = state.panel.borrow_mut();
            let panel = panel.get_or_insert_with(|| panel::build(mtm));
            if panel.frame() != rect {
                panel.setFrame_display(rect, false);
            }
            if !panel.isVisible() {
                panel.orderFrontRegardless();
            }
        } else {
            state.hide();
        }
    }
}
