//! Remember the size and the place of the window, and whether it was maximized.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};
use tauri::WebviewWindow;
use windows::Win32::{
    Foundation::{HWND, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect},
    UI::WindowsAndMessaging::{
        GetWindowRect, IsIconic, IsZoomed, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowPos,
    },
};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
struct Place {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    #[serde(default)]
    maximized: bool,
}
impl Place {
    fn valid(&self) -> bool {
        let sane = |n: i32| (-100_000..100_000).contains(&n);
        sane(self.x) && sane(self.y) && sane(self.width) && sane(self.height)
            // Smaller than the minimum of tauri.conf.json at any scale.
            && self.width >= 300
            && self.height >= 300
    }
    fn rect(&self) -> RECT {
        RECT {
            left: self.x,
            top: self.y,
            right: self.x + self.width,
            bottom: self.y + self.height,
        }
    }
    /// A monitor may be gone or have another resolution. The title bar has to
    /// stay within reach. A window that is only partly outside is respected.
    fn fit(mut self, work: RECT) -> Self {
        let (wide, high) = (work.right - work.left, work.bottom - work.top);
        // Snapped windows exceed the screen by their invisible borders.
        const BORDER: i32 = 24;
        if self.width > wide + BORDER {
            self.width = wide;
        }
        if self.height > high + BORDER {
            self.height = high;
        }
        let shown = (self.x + self.width).min(work.right) - self.x.max(work.left);
        if shown < 240 {
            self.x = self
                .x
                .clamp(work.left, (work.right - self.width).max(work.left));
        }
        if self.y < work.top - BORDER || self.y > work.bottom - 80 {
            self.y = self
                .y
                .clamp(work.top, (work.bottom - self.height).max(work.top));
        }
        self
    }
}

// The size before maximizing is the one to go back to. Minimized, nothing is read.
fn current(window: HWND, last: Option<Place>) -> Option<Place> {
    let mut rect = RECT::default();
    // SAFETY: these calls only read, and fail if the window no longer exists.
    unsafe {
        if IsIconic(window).as_bool() {
            return last;
        }
        if IsZoomed(window).as_bool() {
            return last.map(|p| Place {
                maximized: true,
                ..p
            });
        }
        GetWindowRect(window, &mut rect).ok()?;
    }
    Some(Place {
        x: rect.left,
        y: rect.top,
        width: rect.right - rect.left,
        height: rect.bottom - rect.top,
        maximized: false,
    })
    .filter(Place::valid)
    .or(last)
}

pub(crate) struct Keeper {
    file: PathBuf,
    // What the file holds and what was seen the last time.
    seen: Mutex<(Option<Place>, Option<Place>)>,
}
impl Keeper {
    pub(crate) fn open(folder: &Path) -> Self {
        let file = folder.join("window.json");
        let saved = fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice::<Place>(&b).ok())
            .filter(Place::valid);
        Self {
            file,
            seen: Mutex::new((saved, saved)),
        }
    }
    /// The window is still hidden, so it does not jump.
    pub(crate) fn restore(&self, window: &WebviewWindow) {
        let mut seen = self.seen.lock().unwrap();
        let Ok(handle) = window.hwnd() else { return };
        if let Some(saved) = seen.0 {
            // SAFETY: plain data and a window of this process.
            let place = unsafe {
                let mut info = MONITORINFO {
                    cbSize: size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                let monitor = MonitorFromRect(&saved.rect(), MONITOR_DEFAULTTONEAREST);
                if !GetMonitorInfoW(monitor, &mut info).as_bool() {
                    return;
                }
                saved.fit(info.rcWork)
            };
            // Another scale resizes the window on arrival. The second time it is there.
            for _ in 0..2 {
                // SAFETY: as above.
                let _ = unsafe {
                    SetWindowPos(
                        handle,
                        None,
                        place.x,
                        place.y,
                        place.width,
                        place.height,
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    )
                };
            }
            seen.1 = Some(place);
            if place.maximized {
                let _ = window.maximize();
            }
        } else {
            // Maximizing at once still leaves a size to go back to.
            seen.1 = current(handle, None);
        }
    }
    /// Writes once the window has stopped changing, or at once when it closes.
    pub(crate) fn update(&self, window: HWND, closing: bool) {
        let mut seen = self.seen.lock().unwrap();
        let now = current(window, seen.1);
        let settled = closing || now == seen.1;
        seen.1 = now;
        if let Some(place) = now
            && settled
            && now != seen.0
            && self.save(place).is_ok()
        {
            seen.0 = now;
        }
    }
    fn save(&self, place: Place) -> std::io::Result<()> {
        let next = self.file.with_extension("tmp");
        fs::write(&next, serde_json::to_vec(&place)?)?;
        fs::rename(next, &self.file)
    }
}

/// Windows can shut down without closing the window first, so it is also saved
/// while Nexo runs.
pub(crate) fn watch(keeper: std::sync::Arc<Keeper>, window: WebviewWindow) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let Ok(handle) = window.hwnd() else { return };
            keeper.update(handle, false);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    const WORK: RECT = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    fn place(x: i32, y: i32, width: i32, height: i32) -> Place {
        Place {
            x,
            y,
            width,
            height,
            maximized: false,
        }
    }

    #[test]
    fn a_window_in_reach_keeps_its_exact_place() {
        for p in [
            place(100, 80, 1320, 840),
            place(-7, 0, 974, 1047),
            place(1500, 600, 1000, 700),
            place(-600, 10, 1000, 700),
        ] {
            assert_eq!(p.fit(WORK), p);
        }
    }

    #[test]
    fn a_window_from_a_missing_monitor_comes_back_whole() {
        assert_eq!(
            place(2500, 100, 1000, 700).fit(WORK),
            place(920, 100, 1000, 700)
        );
        assert_eq!(
            place(100, -900, 1000, 700).fit(WORK),
            place(100, 0, 1000, 700)
        );
        assert_eq!(
            place(-3000, 2000, 3840, 2100).fit(WORK),
            place(0, 0, 1920, 1040)
        );
    }

    #[test]
    fn a_damaged_file_is_ignored_and_a_good_one_comes_back() {
        let root = tempfile::tempdir().unwrap();
        for text in ["", "{}", r#"{"x":0,"y":0,"width":5,"height":900}"#] {
            fs::write(root.path().join("window.json"), text).unwrap();
            assert_eq!(Keeper::open(root.path()).seen.lock().unwrap().0, None);
        }
        let p = Place {
            maximized: true,
            ..place(-1200, 40, 900, 700)
        };
        Keeper::open(root.path()).save(p).unwrap();
        assert_eq!(Keeper::open(root.path()).seen.lock().unwrap().0, Some(p));
    }
}
