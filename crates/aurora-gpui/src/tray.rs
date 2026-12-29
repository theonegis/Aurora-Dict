//! Native tray callbacks only enqueue commands. GPUI owns the window and handles quit.
use gpui::{App, Window};
pub use platform::Tray;

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Show,
    Quit,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Unavailable,
}

fn labels(english: bool) -> [&'static str; 2] {
    if english {
        ["Show window", "Quit"]
    } else {
        ["显示窗口", "退出应用"]
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use ksni::blocking::{Handle, TrayMethods};
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    };

    struct Item {
        name: &'static str,
        icon: ksni::Icon,
        english: bool,
        online: Arc<AtomicBool>,
        tx: mpsc::Sender<Action>,
    }

    impl ksni::Tray for Item {
        fn id(&self) -> String {
            env!("CARGO_PKG_NAME").into()
        }
        fn title(&self) -> String {
            self.name.into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            vec![self.icon.clone()]
        }
        fn activate(&mut self, _: i32, _: i32, _: Option<String>) {
            let _ = self.tx.send(Action::Show);
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            let [show, quit] = labels(self.english);
            vec![
                ksni::menu::StandardItem {
                    label: show.into(),
                    activate: Box::new(|item: &mut Self, _| {
                        let _ = item.tx.send(Action::Show);
                    }),
                    ..Default::default()
                }
                .into(),
                ksni::menu::StandardItem {
                    label: quit.into(),
                    activate: Box::new(|item: &mut Self, _| {
                        let _ = item.tx.send(Action::Quit);
                    }),
                    ..Default::default()
                }
                .into(),
            ]
        }
        fn tray_unavailable(&self, _: ksni::Error) -> bool {
            self.online.store(false, Ordering::Release);
            let _ = self.tx.send(Action::Unavailable);
            true // Watch for the desktop panel to return.
        }
        fn tray_available(&self) {
            self.online.store(true, Ordering::Release);
        }
    }

    pub struct Tray {
        rx: mpsc::Receiver<Action>,
        online: Arc<AtomicBool>,
        handle: Handle<Item>,
        english: bool,
    }

    impl Tray {
        pub fn new(name: &'static str, png: &[u8], english: bool) -> Option<Self> {
            let image = image::load_from_memory(png).ok()?.into_rgba8();
            let (width, height) = image.dimensions();
            let mut data = image.into_raw();
            for rgba in data.chunks_exact_mut(4) {
                rgba.rotate_right(1); // StatusNotifierItem uses network-order ARGB.
            }
            let (tx, rx) = mpsc::channel();
            let online = Arc::new(AtomicBool::new(true));
            let item = Item {
                name,
                icon: ksni::Icon {
                    width: width as i32,
                    height: height as i32,
                    data,
                },
                english,
                online: online.clone(),
                tx,
            };
            let handle = item.assume_sni_available(true).spawn().ok()?;
            Some(Self {
                rx,
                online,
                handle,
                english,
            })
        }

        pub fn available(&self) -> bool {
            self.online.load(Ordering::Acquire) && !self.handle.is_stopped()
        }

        pub fn poll(&mut self) -> Option<Action> {
            if let Ok(action) = self.rx.try_recv() {
                return Some(action);
            }
            if self.handle.is_stopped() && self.online.swap(false, Ordering::AcqRel) {
                return Some(Action::Unavailable);
            }
            None
        }

        pub fn set_english(&mut self, english: bool) {
            if self.english != english {
                self.english = english;
                self.handle.update(|item| item.english = english);
            }
        }
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
mod platform {
    use super::*;
    use tray_icon::{
        menu::{Menu, MenuEvent, MenuItem},
        Icon, TrayIcon, TrayIconBuilder,
    };

    pub struct Tray {
        _icon: TrayIcon,
        show: MenuItem,
        quit: MenuItem,
    }

    impl Tray {
        pub fn new(name: &'static str, png: &[u8], english: bool) -> Option<Self> {
            let image = image::load_from_memory(png).ok()?.into_rgba8();
            let (width, height) = image.dimensions();
            let icon = Icon::from_rgba(image.into_raw(), width, height).ok()?;
            let [show, quit] = labels(english).map(|s| MenuItem::new(s, true, None));
            let menu = Menu::with_items(&[&show, &quit]).ok()?;
            let icon = TrayIconBuilder::new()
                .with_tooltip(name)
                .with_icon(icon)
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(true)
                .build()
                .ok()?;
            // The menu supplies both actions. Do not accumulate unused mouse events.
            tray_icon::TrayIconEvent::set_event_handler(Some(|_| {}));
            Some(Self {
                _icon: icon,
                show,
                quit,
            })
        }

        pub fn available(&self) -> bool {
            true
        }

        pub fn poll(&mut self) -> Option<Action> {
            while let Ok(event) = MenuEvent::receiver().try_recv() {
                if &event.id == self.show.id() {
                    return Some(Action::Show);
                }
                if &event.id == self.quit.id() {
                    return Some(Action::Quit);
                }
            }
            None
        }

        pub fn set_english(&mut self, english: bool) {
            let [show, quit] = labels(english);
            self.show.set_text(show);
            self.quit.set_text(quit);
        }
    }
}

// GPUI 0.2.2 does not expose X11 raw handles. Only withdraw the active
// client if its PID matches ours. Remember the XID while it is unmapped.
#[cfg(target_os = "linux")]
mod x11 {
    use gpui::App;
    use x11rb::{
        connection::Connection,
        protocol::xproto::{AtomEnum, ConnectionExt},
    };

    struct Hidden(u32);
    impl gpui::Global for Hidden {}

    pub fn set_visible(cx: &mut App, visible: bool) -> Option<()> {
        if visible && cx.try_global::<Hidden>().is_none() {
            return None;
        }
        let (conn, screen) = x11rb::connect(None).ok()?;
        let property = |window, name, kind| {
            let atom = conn.intern_atom(true, name).ok()?.reply().ok()?.atom;
            let reply = conn
                .get_property(false, window, atom, kind, 0, 1)
                .ok()?
                .reply()
                .ok()?;
            let value = reply.value32()?.next();
            value
        };
        let id = if visible {
            cx.try_global::<Hidden>()?.0
        } else {
            property(
                conn.setup().roots[screen].root,
                b"_NET_ACTIVE_WINDOW",
                AtomEnum::WINDOW,
            )?
        };
        if property(id, b"_NET_WM_PID", AtomEnum::CARDINAL)? != std::process::id() {
            return None;
        }
        if visible {
            conn.map_window(id).ok()?.check().ok()?;
            cx.remove_global::<Hidden>();
        } else {
            conn.unmap_window(id).ok()?.check().ok()?;
            cx.set_global(Hidden(id));
        }
        Some(())
    }
}

#[cfg(target_os = "windows")]
fn windows_visibility(window: &Window, visible: bool) -> bool {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::{ShowWindowAsync, SW_HIDE, SW_SHOW};
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        return false;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return false;
    };
    // The borrowed HWND belongs to this live GPUI window.
    unsafe {
        ShowWindowAsync(
            handle.hwnd.get() as _,
            if visible { SW_SHOW } else { SW_HIDE },
        ) != 0
    }
}

pub fn hide(_window: &mut Window, _cx: &mut App) -> bool {
    #[cfg(target_os = "linux")]
    {
        // Wayland owns the task switcher. Keep the live surface so activation
        // can restore this window and its in-progress state.
        if _cx.compositor_name() == "X11" {
            x11::set_visible(_cx, false).is_some()
        } else {
            _window.minimize_window();
            true
        }
    }
    #[cfg(target_os = "windows")]
    {
        windows_visibility(_window, false)
    }
    #[cfg(target_os = "macos")]
    {
        _cx.hide();
        true
    }
}

pub fn show(window: &mut Window, _cx: &mut App) {
    #[cfg(target_os = "linux")]
    x11::set_visible(_cx, true);
    #[cfg(target_os = "windows")]
    windows_visibility(window, true);
    #[cfg(target_os = "macos")]
    _cx.activate(true);
    window.activate_window();
}
