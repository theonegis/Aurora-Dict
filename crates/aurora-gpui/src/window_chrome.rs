//! Cross-platform window title bar and native macOS traffic-light alignment.
//! Linux uses GTK/Adwaita-style circular controls on the right, Windows uses
//! Fluent-style caption controls on the right, and macOS keeps native AppKit
//! traffic lights on the left.
use crate::Desktop;
use gpui::{
    prelude::FluentBuilder as _, App, Background, Context, Div, Hsla, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Pixels, Render, RenderOnce,
    StatefulInteractiveElement as _, Styled as _, Window, WindowControlArea, div, px, rgb, svg,
};
use gpui_component::tooltip::Tooltip;

pub const MAC_TITLE_BAR_HEIGHT: f32 = 38.;
pub const LINUX_TITLE_BAR_HEIGHT: f32 = 38.;
pub const WINDOWS_TITLE_BAR_HEIGHT: f32 = 34.;
pub const GTK_CONTROL_SIZE: f32 = 28.;
pub const GTK_CONTROL_ICON_SIZE: f32 = 14.;
pub const GTK_CONTROL_GAP: f32 = 6.;
pub const GTK_CONTROL_RIGHT_PADDING: f32 = 8.;
pub const WINDOWS_CONTROL_WIDTH: f32 = 46.;
pub const WINDOWS_CONTROL_ICON_SIZE: f32 = 12.;

/// Avoid a separate DWM transition of the native frame while GPUI restores
/// its rendering surface. This setting applies only to this window.
#[cfg(all(target_os = "windows", not(test)))]
pub fn configure_window_transitions(window: &Window) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ffi::c_void;

    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            attribute: u32,
            value: *const c_void,
            size: u32,
        ) -> i32;
    }

    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    const TRANSITIONS_FORCEDISABLED: u32 = 3;
    let disabled: i32 = 1;
    // The HWND belongs to the live GPUI window and is used on its UI thread.
    let result = unsafe {
        DwmSetWindowAttribute(
            handle.hwnd.get() as *mut c_void,
            TRANSITIONS_FORCEDISABLED,
            (&disabled as *const i32).cast(),
            std::mem::size_of_val(&disabled) as u32,
        )
    };
    if result < 0 {
        log::warn!("Could not configure window transitions: {result:#x}");
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChromePlatform {
    Mac,
    Windows,
    Linux,
}

impl ChromePlatform {
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    pub const fn title_bar_height(self) -> f32 {
        match self {
            Self::Mac => MAC_TITLE_BAR_HEIGHT,
            Self::Windows => WINDOWS_TITLE_BAR_HEIGHT,
            Self::Linux => LINUX_TITLE_BAR_HEIGHT,
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub const fn controls_on_left(self) -> bool {
        matches!(self, Self::Mac)
    }

    pub const fn renders_in_app_controls(self) -> bool {
        !matches!(self, Self::Mac)
    }

    pub const fn button_width(self) -> f32 {
        match self {
            Self::Mac => 0.,
            Self::Windows => WINDOWS_CONTROL_WIDTH,
            Self::Linux => GTK_CONTROL_SIZE,
        }
    }

    pub const fn icon_size(self) -> f32 {
        match self {
            Self::Mac => 0.,
            Self::Windows => WINDOWS_CONTROL_ICON_SIZE,
            Self::Linux => GTK_CONTROL_ICON_SIZE,
        }
    }
}

struct CaptionPress(bool);

impl Render for CaptionPress {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Control {
    Minimize,
    Zoom,
    Close,
}

impl Control {
    fn id(self) -> &'static str {
        match self {
            Self::Minimize => "caption-minimize",
            Self::Zoom => "caption-zoom",
            Self::Close => "caption-close",
        }
    }

    fn area(self) -> WindowControlArea {
        match self {
            Self::Minimize => WindowControlArea::Min,
            Self::Zoom => WindowControlArea::Max,
            Self::Close => WindowControlArea::Close,
        }
    }

    fn icon_path(self, platform: ChromePlatform, expanded: bool) -> &'static str {
        match platform {
            ChromePlatform::Linux => match self {
                Self::Close => "icons/window-controls/window-close.svg",
                Self::Minimize => "icons/window-controls/window-minimize.svg",
                Self::Zoom if expanded => "icons/window-controls/window-restore.svg",
                Self::Zoom => "icons/window-controls/window-maximize.svg",
            },
            ChromePlatform::Windows | ChromePlatform::Mac => match self {
                Self::Close => "icons/window-close.svg",
                Self::Minimize => "icons/window-minimize.svg",
                Self::Zoom if expanded => "icons/window-restore.svg",
                Self::Zoom => "icons/window-maximize.svg",
            },
        }
    }

    fn label_key(self, expanded: bool) -> &'static str {
        match self {
            Self::Minimize => "最小化",
            Self::Zoom if expanded => "还原窗口",
            Self::Zoom => "最大化",
            Self::Close => "关闭窗口",
        }
    }
}

#[derive(IntoElement)]
struct LinuxDragArea {
    brand: Div,
    maximize: bool,
    window_menu: bool,
}

impl RenderOnce for LinuxDragArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let press = window.use_keyed_state("caption-press", cx, |_, _| CaptionPress(false));
        let maximize = self.maximize;
        let mut drag_area = div()
            .id("title-bar-drag")
            .debug_selector(|| "title-bar-drag".into())
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .items_center()
            .px(px(12.))
            .window_control_area(WindowControlArea::Drag)
            .child(self.brand)
            .on_mouse_down(
                MouseButton::Left,
                window.listener_for(
                    &press,
                    move |pressed, event: &gpui::MouseDownEvent, window, _| {
                        pressed.0 = event.click_count == 1;
                        if event.click_count == 2 && maximize {
                            window.zoom_window();
                        }
                    },
                ),
            )
            .on_mouse_down_out(window.listener_for(&press, |pressed, _, _, _| pressed.0 = false))
            .on_mouse_up(
                MouseButton::Left,
                window.listener_for(&press, |pressed, _, _, _| pressed.0 = false),
            )
            .on_mouse_move(window.listener_for(
                &press,
                |pressed, event: &gpui::MouseMoveEvent, window, _| {
                    if std::mem::take(&mut pressed.0)
                        && event.pressed_button == Some(MouseButton::Left)
                    {
                        window.start_window_move();
                    }
                },
            ));
        if self.window_menu {
            drag_area = drag_area.on_mouse_down(MouseButton::Right, |event, window, _| {
                window.show_window_menu(event.position);
            });
        }
        drag_area
    }
}

pub(crate) fn title_bar(
    brand: Div,
    background: Background,
    border_color: Hsla,
    dark: bool,
    language: &str,
    top_radii: (Pixels, Pixels),
    window: &mut Window,
    cx: &mut Context<Desktop>,
) -> impl IntoElement + use<> {
    let platform = ChromePlatform::current();
    let controls = window.window_controls();
    let active = window.is_window_active();
    let fullscreen = window.is_fullscreen();
    let maximized = window.is_maximized();
    let brand = brand.opacity(if active { 1.0 } else { 0.65 });

    let bar = div()
        .id("title-bar")
        .debug_selector(|| "title-bar".into())
        .flex()
        .w_full()
        .h(px(platform.title_bar_height()))
        .flex_shrink_0()
        .items_center()
        .bg(background)
        .rounded_tl(top_radii.0)
        .rounded_tr(top_radii.1)
        .border_b_1()
        .border_color(border_color);

    if !platform.renders_in_app_controls() {
        let left_inset = if fullscreen { 12. } else { 78. };
        let drag_area = div()
            .id("title-bar-drag")
            .debug_selector(|| "title-bar-drag".into())
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .items_center()
            .pr(px(12.))
            .window_control_area(WindowControlArea::Drag)
            .child(brand)
            .on_mouse_down(MouseButton::Left, |event, window, _| {
                if event.click_count == 2 {
                    window.titlebar_double_click();
                } else if event.click_count == 1 {
                    begins_drag(window);
                }
            });
        return bar.pl(px(left_inset)).child(drag_area.into_any_element());
    }

    let drag_slot = if platform == ChromePlatform::Windows {
        // Rely on WindowControlArea::Drag (HTCAPTION) and leave a 4px top strip
        // when restored so top-edge resizing remains easy to grab while keeping
        // caption buttons flush.
        let drag_area = div()
            .id("title-bar-drag")
            .debug_selector(|| "title-bar-drag".into())
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .items_center()
            .px(px(12.))
            .window_control_area(WindowControlArea::Drag)
            .child(brand);
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .when(!maximized && !fullscreen, |slot| slot.py(px(4.)))
            .child(drag_area)
            .into_any_element()
    } else {
        LinuxDragArea {
            brand,
            maximize: controls.maximize,
            window_menu: controls.window_menu,
        }
        .into_any_element()
    };

    let buttons = div()
        .id("window-controls")
        .debug_selector(|| "window-controls".into())
        .flex()
        .items_center()
        .h_full()
        .flex_shrink_0()
        .map(|group| match platform {
            ChromePlatform::Linux => group
                .pl(px(GTK_CONTROL_GAP))
                .pr(px(GTK_CONTROL_RIGHT_PADDING))
                .gap(px(GTK_CONTROL_GAP)),
            ChromePlatform::Windows | ChromePlatform::Mac => group.gap_0().pr_0(),
        })
        .children(
            [Control::Minimize, Control::Zoom, Control::Close]
                .into_iter()
                .filter_map(|action| {
                    let available = match action {
                        Control::Close => true,
                        Control::Minimize => controls.minimize,
                        Control::Zoom => controls.maximize || fullscreen,
                    };
                    available.then(|| caption_button(action, platform, dark, active, language, window, cx))
                }),
        );

    bar.child(drag_slot).child(buttons)
}

fn caption_button(
    action: Control,
    platform: ChromePlatform,
    dark: bool,
    active: bool,
    language: &str,
    window: &Window,
    cx: &mut Context<Desktop>,
) -> impl IntoElement + use<> {
    let is_windows = platform == ChromePlatform::Windows;
    let is_close = matches!(action, Control::Close);
    let native_buttons = is_windows && !window.is_fullscreen();
    let expanded = window.is_fullscreen() || window.is_maximized();
    let label = aurora_gpui::locale::text(language, action.label_key(expanded));
    let ink_base: Hsla = rgb(if dark { 0xe6f6f4 } else { 0x16383e }).into();
    let icon_color = ink_base.alpha(if active { 1.0 } else { 0.65 });

    let mut icon = svg()
        .path(action.icon_path(platform, expanded))
        .flex_shrink_0()
        .size(px(platform.icon_size()))
        .text_color(icon_color);
    if is_close {
        icon = icon.group_hover("caption-close", |style| style.text_color(rgb(0xffffff)));
    }

    let button = div()
        .id(action.id())
        .debug_selector(move || action.id().into())
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .text_color(icon_color)
        .when(is_close, |el| el.group("caption-close"))
        .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx));

    let button = if is_windows {
        let hover_bg = if is_close {
            Hsla::from(rgb(0xc42b1c))
        } else if dark {
            Hsla::from(rgb(0xffffff)).alpha(0.075)
        } else {
            Hsla::from(rgb(0x000000)).alpha(0.055)
        };
        let active_bg = if is_close {
            Hsla::from(rgb(0xb32719))
        } else if dark {
            Hsla::from(rgb(0xffffff)).alpha(0.12)
        } else {
            Hsla::from(rgb(0x000000)).alpha(0.09)
        };
        let close_fg = Hsla::from(rgb(0xffffff));
        button
            .w(px(platform.button_width()))
            .h_full()
            .when(native_buttons, |el| el.window_control_area(action.area()))
            .hover(move |style| {
                if is_close {
                    style.bg(hover_bg).text_color(close_fg)
                } else {
                    style.bg(hover_bg)
                }
            })
            .active(move |style| {
                if is_close {
                    style.bg(active_bg).text_color(close_fg)
                } else {
                    style.bg(active_bg)
                }
            })
            .child(icon)
    } else {
        // Linux/GTK Adwaita-style headerbar buttons: 28px circles with a clear
        // persistent translucent fill, Colloid symbolic glyphs, and red close hover.
        let idle_bg = ink_base.alpha(if dark { 0.095 } else { 0.065 });
        let hover_bg = if is_close {
            Hsla::from(rgb(0xe01b24))
        } else {
            ink_base.alpha(if dark { 0.165 } else { 0.125 })
        };
        let active_bg = if is_close {
            Hsla::from(rgb(0xc01c28))
        } else {
            ink_base.alpha(if dark { 0.24 } else { 0.185 })
        };
        let close_fg = Hsla::from(rgb(0xffffff));
        button
            .size(px(platform.button_width()))
            .rounded_full()
            .bg(idle_bg)
            .hover(move |style| {
                if is_close {
                    style.bg(hover_bg).text_color(close_fg)
                } else {
                    style.bg(hover_bg)
                }
            })
            .active(move |style| {
                if is_close {
                    style.bg(active_bg).text_color(close_fg)
                } else {
                    style.bg(active_bg)
                }
            })
            .child(icon)
    };

    button.when(!native_buttons, |el| {
        el.on_click(cx.listener(move |this, _, window, cx| match action {
            Control::Close => this.close_requested(window, cx),
            Control::Minimize => window.minimize_window(),
            Control::Zoom if window.is_fullscreen() => window.toggle_fullscreen(),
            Control::Zoom => window.zoom_window(),
        }))
    })
}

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
            use aurora_gpui::window_size::{MAX_HEIGHT, MAX_WIDTH, MIN_HEIGHT, MIN_WIDTH};
            let _: () =
                msg_send![native, setContentMinSize:NSSize::new(MIN_WIDTH as f64, MIN_HEIGHT as f64)];
            let _: () =
                msg_send![native, setContentMaxSize:NSSize::new(MAX_WIDTH as f64, MAX_HEIGHT as f64)];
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
#[allow(unexpected_cfgs)]
fn begins_drag(window: &Window) {
    if let Some(native) = native_window(window) {
        use cocoa::base::id;
        use objc::{class, msg_send, sel, sel_impl};
        unsafe {
            let app: id = msg_send![class!(NSApplication), sharedApplication];
            let event: id = msg_send![app, currentEvent];
            if !event.is_null() {
                let _: () = msg_send![native, performWindowDragWithEvent: event];
            }
        }
    }
}

#[cfg(any(not(target_os = "macos"), test))]
fn begins_drag(_: &Window) {}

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
        appkit::{NSWindowButton, NSWindowStyleMask},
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
        if style & NSWindowStyleMask::NSFullScreenWindowMask.bits() != 0 {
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
            let button: id = msg_send![native, standardWindowButton:kind];
            if button == nil {
                continue;
            }
            let parent: id = msg_send![button, superview];
            if parent == nil {
                continue;
            }
            let frame: NSRect = msg_send![button, frame];
            let target = NSPoint::new(
                bounds.origin.x + 14. + 20. * i as f64,
                bounds.origin.y + bounds.size.height
                    - (f64::from(MAC_TITLE_BAR_HEIGHT) + frame.size.height) * 0.5,
            );
            let origin: NSPoint = msg_send![parent, convertPoint:target fromView:content];
            let _: () = msg_send![button, setFrameOrigin:origin];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn platform_button_placement_and_dimensions_match_os_conventions() {
        assert!(ChromePlatform::Mac.controls_on_left());
        assert!(!ChromePlatform::Mac.renders_in_app_controls());
        assert_eq!(ChromePlatform::Mac.title_bar_height(), 38.);

        assert!(!ChromePlatform::Windows.controls_on_left());
        assert!(ChromePlatform::Windows.renders_in_app_controls());
        assert_eq!(ChromePlatform::Windows.title_bar_height(), 34.);
        assert_eq!(ChromePlatform::Windows.button_width(), 46.);
        assert_eq!(ChromePlatform::Windows.icon_size(), 12.);

        assert!(!ChromePlatform::Linux.controls_on_left());
        assert!(ChromePlatform::Linux.renders_in_app_controls());
        assert_eq!(ChromePlatform::Linux.title_bar_height(), 38.);
        assert_eq!(ChromePlatform::Linux.button_width(), 28.);
        assert_eq!(ChromePlatform::Linux.icon_size(), 14.);
    }

    #[test]
    fn icon_paths_use_gtk_glyphs_on_linux_and_system_glyphs_on_windows() {
        assert_eq!(
            Control::Minimize.icon_path(ChromePlatform::Linux, false),
            "icons/window-controls/window-minimize.svg"
        );
        assert_eq!(
            Control::Zoom.icon_path(ChromePlatform::Linux, false),
            "icons/window-controls/window-maximize.svg"
        );
        assert_eq!(
            Control::Zoom.icon_path(ChromePlatform::Linux, true),
            "icons/window-controls/window-restore.svg"
        );
        assert_eq!(
            Control::Close.icon_path(ChromePlatform::Linux, false),
            "icons/window-controls/window-close.svg"
        );

        assert_eq!(
            Control::Minimize.icon_path(ChromePlatform::Windows, false),
            "icons/window-minimize.svg"
        );
        assert_eq!(
            Control::Zoom.icon_path(ChromePlatform::Windows, false),
            "icons/window-maximize.svg"
        );
        assert_eq!(
            Control::Zoom.icon_path(ChromePlatform::Windows, true),
            "icons/window-restore.svg"
        );
        assert_eq!(
            Control::Close.icon_path(ChromePlatform::Windows, false),
            "icons/window-close.svg"
        );
    }

    #[test]
    fn control_tooltips_are_localized_in_chinese_and_english() {
        assert_eq!(
            aurora_gpui::locale::text("zh", Control::Minimize.label_key(false)),
            "最小化"
        );
        assert_eq!(
            aurora_gpui::locale::text("en", Control::Minimize.label_key(false)),
            "Minimize"
        );
        assert_eq!(
            aurora_gpui::locale::text("zh", Control::Zoom.label_key(false)),
            "最大化"
        );
        assert_eq!(
            aurora_gpui::locale::text("en", Control::Zoom.label_key(false)),
            "Maximize"
        );
        assert_eq!(
            aurora_gpui::locale::text("zh", Control::Zoom.label_key(true)),
            "还原窗口"
        );
        assert_eq!(
            aurora_gpui::locale::text("en", Control::Zoom.label_key(true)),
            "Restore Window"
        );
        assert_eq!(
            aurora_gpui::locale::text("zh", Control::Close.label_key(false)),
            "关闭窗口"
        );
        assert_eq!(
            aurora_gpui::locale::text("en", Control::Close.label_key(false)),
            "Close Window"
        );
    }
}
