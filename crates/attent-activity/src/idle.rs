//! Idle duration only. Never install a keyboard or mouse hook.
use std::time::Duration;

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use crate::wayland_idle;
    use x11_dl::{xlib, xss};

    pub enum InputIdleMonitor {
        Wayland(wayland_idle::InputIdleMonitor),
        X11(XIdle),
        Unavailable,
    }
    pub struct XIdle {
        x: xlib::Xlib,
        ss: xss::Xss,
        display: *mut xlib::Display,
    }
    impl XIdle {
        fn open() -> Option<Self> {
            let x = xlib::Xlib::open().ok()?;
            let ss = xss::Xss::open().ok()?;
            // This connection is owned by and used on the analysis thread only.
            let display = unsafe { (x.XOpenDisplay)(std::ptr::null()) };
            if display.is_null() {
                return None;
            }
            let connection = Self { x, ss, display };
            let (mut event, mut error) = (0, 0);
            let available = unsafe {
                (connection.ss.XScreenSaverQueryExtension)(display, &mut event, &mut error)
            };
            (available != 0).then_some(connection)
        }
        fn idle(&self) -> Option<Duration> {
            // The extension initializes the output struct only on success.
            let mut info = std::mem::MaybeUninit::uninit();
            unsafe {
                let root = (self.x.XDefaultRootWindow)(self.display);
                if (self.ss.XScreenSaverQueryInfo)(self.display, root, info.as_mut_ptr()) == 0 {
                    return None;
                }
                Some(Duration::from_millis(info.assume_init().idle as u64))
            }
        }
    }
    impl Drop for XIdle {
        fn drop(&mut self) {
            unsafe {
                (self.x.XCloseDisplay)(self.display);
            }
        }
    }
    impl InputIdleMonitor {
        pub fn start() -> Self {
            if std::env::var_os("WAYLAND_DISPLAY").is_some()
                || std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland")
            {
                Self::Wayland(wayland_idle::InputIdleMonitor::start())
            } else {
                XIdle::open().map(Self::X11).unwrap_or(Self::Unavailable)
            }
        }
        pub fn idle_for(&self) -> Option<Duration> {
            match self {
                Self::Wayland(w) => w.idle_for(),
                Self::X11(x) => x.idle(),
                Self::Unavailable => None,
            }
        }
        pub fn source(&self) -> Option<&'static str> {
            match self {
                Self::Wayland(w) => w.source(),
                Self::X11(_) => Some("X11"),
                Self::Unavailable => None,
            }
        }
    }
}
#[cfg(not(target_os = "linux"))]
mod platform {
    use super::*;
    pub struct InputIdleMonitor;
    impl InputIdleMonitor {
        pub fn start() -> Self {
            Self
        }
        pub fn source(&self) -> Option<&'static str> {
            self.idle_for().map(|_| std::env::consts::OS)
        }
        #[cfg(target_os = "windows")]
        pub fn idle_for(&self) -> Option<Duration> {
            #[repr(C)]
            struct LastInputInfo {
                size: u32,
                tick: u32,
            }
            #[link(name = "user32")]
            unsafe extern "system" {
                fn GetLastInputInfo(info: *mut LastInputInfo) -> i32;
            }
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn GetTickCount() -> u32;
            }
            let mut info = LastInputInfo {
                size: std::mem::size_of::<LastInputInfo>() as u32,
                tick: 0,
            };
            // Both values are 32-bit uptime ticks. Subtraction wraps after 49.7 days.
            unsafe {
                if GetLastInputInfo(&mut info) == 0 {
                    return None;
                }
                Some(Duration::from_millis(
                    GetTickCount().wrapping_sub(info.tick) as u64,
                ))
            }
        }
        #[cfg(target_os = "macos")]
        pub fn idle_for(&self) -> Option<Duration> {
            #[link(name = "CoreGraphics", kind = "framework")]
            unsafe extern "C" {
                fn CGEventSourceSecondsSinceLastEventType(state: i32, event: u32) -> f64;
            }
            // Combined session state, any input event. No event contents are requested.
            Duration::try_from_secs_f64(unsafe {
                CGEventSourceSecondsSinceLastEventType(0, u32::MAX)
            })
            .ok()
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        pub fn idle_for(&self) -> Option<Duration> {
            None
        }
    }
}
pub use platform::InputIdleMonitor;
