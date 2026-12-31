#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod system;
mod tools;
mod ui;

use config::GemDexConfig;
use eframe::egui;
use system::tray::TrayController;
use ui::drawer::{DrawerPanel, DRAWER_HEIGHT, DRAWER_WIDTH};
use ui::handle::{compute_viewport_rect, monitor_size_logical, EdgeHandle, HANDLE_LENGTH, HANDLE_THICKNESS};

fn main() -> eframe::Result<()> {
    let config = GemDexConfig::load();

    // Start compact as the edge handle pill flush against the configured edge.
    let viewport = egui::ViewportBuilder::default()
        .with_title("GemDex")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_taskbar(false)
        .with_resizable(false)
        .with_inner_size([HANDLE_THICKNESS, HANDLE_LENGTH]);

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "GemDex",
        options,
        Box::new(move |cc| Ok(Box::new(GemDexApp::new(cc, config)))),
    )
}

#[cfg(windows)]
fn apply_windows_effects(cc: &eframe::CreationContext<'_>) -> bool {
    // Apply real translucent Windows Acrylic blur matching dark matte charcoal (#141414).
    let acrylic_ok = window_vibrancy::apply_acrylic(cc, Some((20, 20, 20, 180))).is_ok();

    // Ensure WS_EX_TOOLWINDOW is set so GemDex stays out of Alt+Tab and the taskbar.
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_TOOLWINDOW,
    };

    if let Ok(handle) = cc.window_handle() {
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            let hwnd = win32.hwnd.get() as *mut core::ffi::c_void;
            unsafe {
                let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_TOOLWINDOW as isize);
            }
        }
    }

    acrylic_ok
}

struct GemDexApp {
    config: GemDexConfig,
    handle: EdgeHandle,
    drawer: DrawerPanel,
    _tray: Option<TrayController>,
    was_focused: bool,
    last_pos: Option<egui::Pos2>,
    last_size: Option<egui::Vec2>,
    #[cfg(windows)]
    acrylic_applied: bool,
}

impl GemDexApp {
    fn new(cc: &eframe::CreationContext<'_>, config: GemDexConfig) -> Self {
        #[cfg(windows)]
        let acrylic_applied = apply_windows_effects(cc);

        // Keep egui base surfaces transparent/translucent so real Windows Acrylic bleeds through.
        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = egui::Color32::TRANSPARENT;
        visuals.panel_fill = egui::Color32::TRANSPARENT;
        visuals.extreme_bg_color = egui::Color32::from_rgba_unmultiplied(26, 26, 26, 175);
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgba_unmultiplied(26, 26, 26, 175);
        visuals.widgets.inactive.bg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 22));
        visuals.widgets.inactive.rounding = egui::Rounding::same(3.0_f32);
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgba_unmultiplied(36, 36, 38, 195);
        visuals.widgets.hovered.bg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(255, 61, 61));
        visuals.widgets.active.bg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(255, 31, 31));
        visuals.selection.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 31, 31, 90);
        visuals.selection.stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(255, 61, 61));
        visuals.window_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 22));
        visuals.popup_shadow = egui::epaint::Shadow::NONE;
        visuals.window_shadow = egui::epaint::Shadow::NONE;
        cc.egui_ctx.set_visuals(visuals);

        let tray = TrayController::new().ok();

        Self {
            config,
            handle: EdgeHandle::new(),
            drawer: DrawerPanel::new(),
            _tray: tray,
            was_focused: true,
            last_pos: None,
            last_size: None,
            #[cfg(windows)]
            acrylic_applied,
        }
    }

    fn sync_viewport_rect(&mut self, ctx: &egui::Context) {
        if self.handle.dragging {
            return;
        }
        let screen = monitor_size_logical(ctx);
        let eased = self.drawer.eased_progress();
        let (target_pos, target_size) =
            compute_viewport_rect(&self.config, screen, eased, DRAWER_WIDTH, DRAWER_HEIGHT);

        let size_changed = self
            .last_size
            .map(|s| (s - target_size).length() > 0.5_f32)
            .unwrap_or(true);
        let pos_changed = self
            .last_pos
            .map(|p| (p - target_pos).length() > 0.5_f32)
            .unwrap_or(true);

        if size_changed {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(target_size));
            self.last_size = Some(target_size);
        }
        if pos_changed {
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(target_pos));
            self.last_pos = Some(target_pos);
        }
    }
}

impl eframe::App for GemDexApp {
    /// Return fully transparent clear color so Windows Acrylic blur is never covered by black.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Color32::TRANSPARENT.to_normalized_gamma_f32()
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // Retry Acrylic once on first real frame if HWND wasn't ready during CreationContext.
        #[cfg(windows)]
        if !self.acrylic_applied {
            self.acrylic_applied = window_vibrancy::apply_acrylic(frame, Some((20, 20, 20, 180))).is_ok();
        }
        #[cfg(not(windows))]
        let _ = frame;

        if let Some(tray) = &self._tray {
            if let Some(action) = tray.poll_action() {
                match action {
                    system::tray::TrayAction::ResetPosition => {
                        self.config = GemDexConfig::default();
                        let _ = self.config.save();
                        self.last_pos = None;
                        self.last_size = None;
                    }
                    system::tray::TrayAction::ToggleStartup => {
                        let next = !self.config.auto_launch;
                        if system::startup::set_auto_launch(next).is_ok() {
                            self.config.auto_launch = next;
                            let _ = self.config.save();
                        }
                    }
                    system::tray::TrayAction::Quit => {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }

        // Advance background tasks, timers, translator thread, and ease-out cubic animation.
        self.drawer.tick(ctx);

        // Auto-hide drawer on focus loss (skip while dragging or eyedropper is active).
        let focused = ctx.input(|i| i.focused);
        if self.was_focused
            && !focused
            && self.drawer.open
            && !self.drawer.sampling_color
            && !self.handle.dragging
        {
            self.drawer.close();
        }
        self.was_focused = focused;

        // Keep window flush against its docked screen edge during open/close & after drag-snap.
        self.sync_viewport_rect(ctx);

        let outer_pos = self.last_pos.unwrap_or(egui::Pos2::ZERO);

        // Render translucent acrylic drawer flush against the outer edge.
        self.drawer.show(ctx, &self.config);

        // Render handle pill & process drag-to-snap / click toggle.
        if self
            .handle
            .show(ctx, &mut self.config, self.drawer.open, outer_pos)
        {
            self.drawer.toggle();
            ctx.request_repaint();
        }
    }
}
