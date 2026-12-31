//! 宿主可能先结束组句。悬停时在命中的一个字上显示不抢焦点的浅色提示，接收这一次点击。

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSEvent, NSPanel, NSView, NSWindowCollectionBehavior,
    NSWindowStyleMask,
};
use objc2_foundation::{NSObjectProtocol, NSRect};

use super::{click, current};
use crate::candidates::POPUP_MENU_LEVEL;
use crate::imk::catch_panic;

define_class!(
    // SAFETY: 无自定义析构，仅在主线程接收 AppKit 回调。
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    struct Glyph;

    impl Glyph {
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            catch_panic("inline_target", || {
                let Some(state) = current() else { return };
                let Some(panel) = state.panel.borrow().clone() else { return };
                if panel.windowNumber() != event.windowNumber() {
                    return;
                }
                let point = panel.convertPointToScreen(event.locationInWindow());
                click::with_active(|c, client| {
                    c.point_inline(client, None, point, event.modifierFlags());
                });
            });
        }
    }
    unsafe impl NSObjectProtocol for Glyph {}
);

pub(super) fn build(mtm: MainThreadMarker) -> Retained<NSPanel> {
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        mtm.alloc::<NSPanel>(),
        NSRect::ZERO,
        NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
        NSBackingStoreType::Buffered,
        false,
    );
    let view = mtm.alloc::<Glyph>().set_ivars(());
    let view: Retained<Glyph> = unsafe { msg_send![super(view), initWithFrame: NSRect::ZERO] };
    panel.setContentView(Some(&view));
    panel.setOpaque(false);
    panel.setHasShadow(false);
    panel.setBackgroundColor(Some(
        &NSColor::controlAccentColor().colorWithAlphaComponent(0.16),
    ));
    panel.setBecomesKeyOnlyIfNeeded(true);
    panel.setHidesOnDeactivate(false);
    panel.setIgnoresMouseEvents(false);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::FullScreenAuxiliary | NSWindowCollectionBehavior::Transient,
    );
    // 主题透明阴影可能延伸到输入行，点字区要能接到这部分点击。
    panel.setLevel(POPUP_MENU_LEVEL + 1);
    panel
}
