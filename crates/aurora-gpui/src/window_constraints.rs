//! Attach OS resize tracking constraints without correcting size notifications.
#[cfg(target_os = "windows")]
mod windows;

pub struct Observer {
    #[cfg(all(target_os = "windows", not(test)))]
    _native: Option<windows::Observer>,
}

pub fn observe(window: &gpui::Window) -> Observer {
    #[cfg(all(target_os = "windows", not(test)))]
    {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let native = HasWindowHandle::window_handle(window)
            .ok()
            .and_then(|handle| {
                let RawWindowHandle::Win32(handle) = handle.as_raw() else {
                    return None;
                };
                match windows::Observer::new(handle.hwnd.get() as _) {
                    Ok(observer) => Some(observer),
                    Err(error) => {
                        log::error!("Installing native window size constraints: {error}");
                        None
                    }
                }
            });
        Observer { _native: native }
    }
    #[cfg(any(not(target_os = "windows"), test))]
    {
        let _ = window;
        Observer {}
    }
}
