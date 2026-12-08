//! Native tracking bounds, queried before Windows changes the window size.
use aurora_gpui::window_size::tracking_limits;
use std::sync::atomic::{AtomicUsize, Ordering};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    UI::{
        HiDpi::GetDpiForWindow,
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            GetClientRect, GetWindowRect, MINMAXINFO, WM_GETMINMAXINFO, WM_NCDESTROY,
        },
    },
};

static NEXT_SUBCLASS: AtomicUsize = AtomicUsize::new(1);

pub(super) struct Observer {
    hwnd: HWND,
    id: usize,
}

impl Observer {
    /// Called on the owning GPUI window thread. No captured window state is
    /// stored in the callback, and each observer gets an independent ID.
    pub(super) fn new(hwnd: HWND) -> std::io::Result<Self> {
        let id = NEXT_SUBCLASS.fetch_add(1, Ordering::Relaxed);
        if unsafe { SetWindowSubclass(hwnd, Some(tracking_proc), id, 0) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Self { hwnd, id })
    }
}

impl Drop for Observer {
    fn drop(&mut self) {
        // Destruction may already have removed the callback. IDs are unique,
        // so a reused HWND cannot accidentally detach another window's hook.
        unsafe {
            RemoveWindowSubclass(self.hwnd, Some(tracking_proc), self.id);
        }
    }
}

fn frame_margins(hwnd: HWND) -> [i32; 2] {
    let mut outer = RECT::default();
    let mut client = RECT::default();
    if unsafe { GetWindowRect(hwnd, &mut outer) } == 0
        || unsafe { GetClientRect(hwnd, &mut client) } == 0
    {
        return [0, 0];
    }
    [
        (outer.right - outer.left - (client.right - client.left)).max(0),
        (outer.bottom - outer.top - (client.bottom - client.top)).max(0),
    ]
}

unsafe extern "system" fn tracking_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    if message == WM_NCDESTROY {
        unsafe {
            RemoveWindowSubclass(hwnd, Some(tracking_proc), id);
        }
    }
    // Preserve GPUI's minimums and Windows' monitor/maximization defaults.
    let result = unsafe { DefSubclassProc(hwnd, message, wparam, lparam) };
    if message == WM_GETMINMAXINFO && lparam != 0 {
        let limits = tracking_limits(unsafe { GetDpiForWindow(hwnd) }, frame_margins(hwnd));
        let info = unsafe { &mut *(lparam as *mut MINMAXINFO) };
        info.ptMinTrackSize.x = info.ptMinTrackSize.x.max(limits.min[0]);
        info.ptMinTrackSize.y = info.ptMinTrackSize.y.max(limits.min[1]);
        let cap = |native: i32, requested: i32, minimum: i32| {
            (if native > 0 {
                native.min(requested)
            } else {
                requested
            })
            .max(minimum)
        };
        info.ptMaxTrackSize.x = cap(info.ptMaxTrackSize.x, limits.max[0], info.ptMinTrackSize.x);
        info.ptMaxTrackSize.y = cap(info.ptMaxTrackSize.y, limits.max[1], info.ptMinTrackSize.y);
        return 0;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::{
        core::w,
        Win32::UI::{
            Shell::GetWindowSubclass,
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, GetSystemMetrics, SendMessageW, SM_CXMAXIMIZED,
                SM_CXMAXTRACK, SM_CXMINTRACK, SM_CYMAXIMIZED, SM_CYMAXTRACK, SM_CYMINTRACK,
                WS_OVERLAPPEDWINDOW,
            },
        },
    };

    struct HiddenWindow(HWND);
    impl HiddenWindow {
        fn new() -> Self {
            let hwnd = unsafe {
                CreateWindowExW(
                    0,
                    w!("STATIC"),
                    w!("Aurora size test"),
                    WS_OVERLAPPEDWINDOW,
                    0,
                    0,
                    700,
                    800,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                )
            };
            assert!(!hwnd.is_null());
            Self(hwnd)
        }
        fn query(&self) -> MINMAXINFO {
            let mut info = MINMAXINFO::default();
            // The OS initializes this structure before a real tracking query.
            // SendMessage alone does not synthesize those default values.
            unsafe {
                info.ptMinTrackSize.x = GetSystemMetrics(SM_CXMINTRACK);
                info.ptMinTrackSize.y = GetSystemMetrics(SM_CYMINTRACK);
                info.ptMaxTrackSize.x = GetSystemMetrics(SM_CXMAXTRACK);
                info.ptMaxTrackSize.y = GetSystemMetrics(SM_CYMAXTRACK);
                info.ptMaxSize.x = GetSystemMetrics(SM_CXMAXIMIZED);
                info.ptMaxSize.y = GetSystemMetrics(SM_CYMAXIMIZED);
            }
            unsafe {
                SendMessageW(self.0, WM_GETMINMAXINFO, 0, &mut info as *mut _ as LPARAM);
            }
            info
        }
    }
    impl Drop for HiddenWindow {
        fn drop(&mut self) {
            unsafe {
                DestroyWindow(self.0);
            }
        }
    }

    #[test]
    fn native_tracking_queries_enforce_limits_without_resizing() {
        let window = HiddenWindow::new();
        let original = window.query();
        let expected = tracking_limits(
            unsafe { GetDpiForWindow(window.0) },
            frame_margins(window.0),
        );
        let mut before = RECT::default();
        assert_ne!(unsafe { GetWindowRect(window.0, &mut before) }, 0);
        let _observer = Observer::new(window.0).unwrap();
        for _ in 0..10 {
            let info = window.query();
            assert_eq!([info.ptMinTrackSize.x, info.ptMinTrackSize.y], expected.min);
            assert_eq!(
                info.ptMaxTrackSize.x,
                original
                    .ptMaxTrackSize
                    .x
                    .min(expected.max[0])
                    .max(expected.min[0])
            );
            assert_eq!(
                info.ptMaxTrackSize.y,
                original
                    .ptMaxTrackSize
                    .y
                    .min(expected.max[1])
                    .max(expected.min[1])
            );
            assert_eq!(
                (info.ptMaxSize.x, info.ptMaxSize.y),
                (original.ptMaxSize.x, original.ptMaxSize.y)
            );
            let mut after = RECT::default();
            assert_ne!(unsafe { GetWindowRect(window.0, &mut after) }, 0);
            assert_eq!(
                (after.left, after.top, after.right, after.bottom),
                (before.left, before.top, before.right, before.bottom)
            );
        }
    }

    #[test]
    fn native_hook_detaches_with_its_owner_and_on_window_destruction() {
        let window = HiddenWindow::new();
        let observer = Observer::new(window.0).unwrap();
        let id = observer.id;
        let mut data = 0;
        assert_ne!(
            unsafe { GetWindowSubclass(window.0, Some(tracking_proc), id, &mut data) },
            0
        );
        drop(observer);
        assert_eq!(
            unsafe { GetWindowSubclass(window.0, Some(tracking_proc), id, &mut data) },
            0
        );
        let observer = Observer::new(window.0).unwrap();
        drop(window);
        drop(observer);
    }
}
