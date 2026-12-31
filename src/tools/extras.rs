use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy)]
pub struct RgbColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl RgbColor {
    pub fn hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn rgb_string(self) -> String {
        format!("rgb({},{},{})", self.r, self.g, self.b)
    }
}

/// Captures the pixel color under the current mouse cursor using Win32 `GetPixel`.
#[cfg(windows)]
pub fn pick_color_at_cursor() -> Option<RgbColor> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{GetDC, GetPixel, ReleaseDC};
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut pt) == 0 {
            return None;
        }
        let hdc = GetDC(std::ptr::null_mut());
        if hdc.is_null() {
            return None;
        }
        let color_ref = GetPixel(hdc, pt.x, pt.y);
        ReleaseDC(std::ptr::null_mut(), hdc);
        if color_ref == u32::MAX {
            return None;
        }
        Some(RgbColor {
            r: (color_ref & 0xFF) as u8,
            g: ((color_ref >> 8) & 0xFF) as u8,
            b: ((color_ref >> 16) & 0xFF) as u8,
        })
    }
}

#[cfg(not(windows))]
pub fn pick_color_at_cursor() -> Option<RgbColor> {
    Some(RgbColor {
        r: 255,
        g: 31,
        b: 31,
    })
}

/// Compact `5m / 15m / 25m` focus countdown timer.
pub struct FocusTimer {
    pub total: Duration,
    pub remaining: Duration,
    pub running: bool,
    last_tick: Option<Instant>,
}

impl FocusTimer {
    pub fn new() -> Self {
        let default = Duration::from_secs(25 * 60);
        Self {
            total: default,
            remaining: default,
            running: false,
            last_tick: None,
        }
    }

    pub fn set_minutes(&mut self, minutes: u64) {
        let dur = Duration::from_secs(minutes * 60);
        self.total = dur;
        self.remaining = dur;
        self.running = true;
        self.last_tick = Some(Instant::now());
    }

    pub fn toggle(&mut self) {
        if self.running {
            self.tick();
            self.running = false;
            self.last_tick = None;
        } else {
            if self.remaining.is_zero() {
                self.remaining = self.total;
            }
            self.running = true;
            self.last_tick = Some(Instant::now());
        }
    }

    pub fn reset(&mut self) {
        self.running = false;
        self.remaining = self.total;
        self.last_tick = None;
    }

    /// Advances the timer and returns `true` if a repaint is needed.
    pub fn tick(&mut self) -> bool {
        if !self.running {
            return false;
        }
        let now = Instant::now();
        if let Some(prev) = self.last_tick {
            let elapsed = now.saturating_duration_since(prev);
            self.remaining = self.remaining.saturating_sub(elapsed);
            if self.remaining.is_zero() {
                self.running = false;
                self.last_tick = None;
                return false;
            }
        }
        self.last_tick = Some(now);
        true
    }

    /// Elapsed fraction in `[0.0, 1.0]` for the top-edge razor-red progress bar.
    pub fn progress(&self) -> f32 {
        if self.total.is_zero() {
            return 0.0;
        }
        let done = self.total.saturating_sub(self.remaining).as_secs_f32();
        (done / self.total.as_secs_f32()).clamp(0.0, 1.0)
    }

    pub fn formatted(&self) -> String {
        let secs = self.remaining.as_secs();
        format!("{:02}:{:02}", secs / 60, secs % 60)
    }
}
