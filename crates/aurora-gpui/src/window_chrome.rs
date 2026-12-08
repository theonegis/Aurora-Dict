//! Keep native macOS controls aligned after AppKit restores its titlebar layout.
//! The content and controls remain in the same opaque native window.
use gpui::Window;

/// Own the notification tokens for exactly the lifetime of this window's view.
pub struct Observer {
    #[cfg(all(target_os = "macos", not(test)))]
    tokens: Vec<cocoa::base::id>,
}

pub fn observe(window: &Window) -> Observer {
    #[cfg(all(target_os = "macos", not(test)))]
    {
        native::observe(window)
    }
    #[cfg(any(not(target_os = "macos"), test))]
    {
        let _ = window;
        Observer {}
    }
}

#[cfg(all(target_os = "macos", not(test)))]
#[allow(unexpected_cfgs)]
mod native {
    use super::*;
    use block::ConcreteBlock;
    use cocoa::{
        base::{id, nil},
        foundation::{NSAutoreleasePool, NSSize, NSString},
    };
    use objc::{class, msg_send, sel, sel_impl};

    pub(super) fn observe(window: &Window) -> Observer {
        let Some(native) = native_window(window) else {
            return Observer { tokens: vec![] };
        };
        // Called on GPUI's AppKit thread. A nil queue invokes synchronously on
        // the posting thread; these window layout notifications are main-thread.
        // The callback captures no window or entity, so it creates no cycle.
        unsafe {
            use aurora_gpui::window_size::{MIN_WIDTH, MIN_HEIGHT, MAX_WIDTH, MAX_HEIGHT};
            let _: () = msg_send![native, setContentMinSize:NSSize::new(MIN_WIDTH as f64, MIN_HEIGHT as f64)];
            let _: () = msg_send![native, setContentMaxSize:NSSize::new(MAX_WIDTH as f64, MAX_HEIGHT as f64)];
            let center: id = msg_send![class!(NSNotificationCenter), defaultCenter];
            let mut tokens = vec![];
            for name in [
                "NSWindowDidDeminiaturizeNotification",
                "NSWindowDidResizeNotification",
                "NSWindowDidBecomeKeyNotification",
                "NSWindowDidExitFullScreenNotification",
            ] {
                let name = NSString::alloc(nil).init_str(name);
                let callback = ConcreteBlock::new(|notification: id| {
                    let window: id = msg_send![notification, object];
                    align_native(window);
                })
                .copy();
                let token: id = msg_send![center, addObserverForName:name object:native queue:nil usingBlock:&*callback];
                let _: () = msg_send![name, release];
                if token != nil {
                    tokens.push(msg_send![token, retain]);
                }
            }
            align_native(native);
            Observer { tokens }
        }
    }
    impl Drop for Observer {
        fn drop(&mut self) {
            // The owning GPUI entity is dropped on its UI thread. Remove the
            // observers before releasing the tokens retained above.
            unsafe {
                let pool = NSAutoreleasePool::new(nil);
                let center: id = msg_send![class!(NSNotificationCenter), defaultCenter];
                for token in self.tokens.drain(..) {
                    let _: () = msg_send![center, removeObserver:token];
                    let _: () = msg_send![token, release];
                }
                let _: () = msg_send![pool, drain];
            }
        }
    }
}

pub fn after_native_layout(window: &mut Window) {
    #[cfg(all(target_os = "macos", not(test)))]
    window.on_next_frame(|window, _| {
        // AppKit can reset native button frames after the activation callback.
        window.on_next_frame(|window, _| align(window));
    });
    #[cfg(any(not(target_os = "macos"), test))]
    let _ = window;
}
#[cfg(all(target_os = "macos", not(test)))]
#[allow(unexpected_cfgs)] // objc 0.2 emits its historical cargo-clippy feature check.
fn align(window: &Window) {
    if let Some(native) = native_window(window) {
        // The NSWindow is borrowed from a live GPUI window on its UI thread.
        unsafe {
            align_native(native);
        }
    }
}
#[cfg(all(target_os = "macos", not(test)))]
#[allow(unexpected_cfgs)]
fn native_window(window: &Window) -> Option<cocoa::base::id> {
    use cocoa::base::{id, nil};
    use objc::{msg_send, sel, sel_impl};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return None;
    };
    unsafe {
        let view = handle.ns_view.as_ptr() as id;
        let native: id = msg_send![view, window];
        (native != nil).then_some(native)
    }
}
#[cfg(all(target_os = "macos", not(test)))]
#[allow(unexpected_cfgs)]
unsafe fn align_native(native: cocoa::base::id) {
    use cocoa::{
        appkit::NSWindowButton,
        base::{id, nil},
        foundation::{NSPoint, NSRect},
    };
    use objc::{msg_send, sel, sel_impl};
    // The notification (or live GPUI handle) keeps this NSWindow valid through
    // the synchronous callback. Never store an unretained window for later use.
    unsafe {
        if native == nil {
            return;
        }
        let style: u64 = msg_send![native, styleMask];
        if style & (1 << 14) != 0 {
            return;
        }
        let content: id = msg_send![native, contentView];
        if content == nil {
            return;
        }
        let bounds: NSRect = msg_send![content, bounds];
        for (i, kind) in [
            NSWindowButton::NSWindowCloseButton,
            NSWindowButton::NSWindowMiniaturizeButton,
            NSWindowButton::NSWindowZoomButton,
        ]
        .into_iter()
        .enumerate()
        {
            let button: id = msg_send![native,standardWindowButton:kind];
            if button == nil {
                continue;
            }
            let parent: id = msg_send![button, superview];
            if parent == nil {
                continue;
            }
            let frame: NSRect = msg_send![button, frame];
            let target = NSPoint::new(
                12. + i as f64 * 23.,
                bounds.size.height - 17. - frame.size.height,
            );
            let origin: NSPoint = msg_send![parent,convertPoint:target fromView:content];
            let _: () = msg_send![button,setFrameOrigin:origin];
        }
    }
}
