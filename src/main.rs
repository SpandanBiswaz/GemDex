#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod system;
mod tools;
mod ui;

use config::GemDexConfig;
use eframe::egui;
use system::tray::TrayController;
use ui::drawer::DrawerPanel;
use ui::handle::EdgeHandle;

fn main() -> eframe::Result<()> {
    let config = GemDexConfig::load();

    let viewport = egui::ViewportBuilder::default()
        .with_title("GemDex")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_taskbar(false)
        .with_resizable(false)
        .with_inner_size([360.0, 440.0]);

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
fn apply_windows_effects(cc: &eframe::CreationContext<'_>) {
    // Apply Windows Acrylic blur matching dark matte charcoal (#141414).
    let _ = window_vibrancy::apply_acrylic(cc, Some((20, 20, 20, 190)));

    // Ensure WS_EX_TOOLWINDOW is set so the window stays out of Alt+Tab and taskbar.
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
}

struct GemDexApp {
    config: GemDexConfig,
    handle: EdgeHandle,
    drawer: DrawerPanel,
    _tray: Option<TrayController>,
    was_focused: bool,
}

impl GemDexApp {
    fn new(cc: &eframe::CreationContext<'_>, config: GemDexConfig) -> Self {
        #[cfg(windows)]
        apply_windows_effects(cc);

        // Apply dark matte charcoal visual style matching AGENTS.md tokens.
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = egui::Color32::from_rgba_unmultiplied(20, 20, 20, 224);
        visuals.extreme_bg_color = egui::Color32::from_rgb(16, 16, 16);
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(26, 26, 26);
        visuals.widgets.inactive.bg_stroke =
            egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 20));
        visuals.widgets.inactive.rounding = egui::Rounding::same(3.0);
        visuals.widgets.hovered.bg_stroke =
            egui::Stroke::new(1.0, egui::Color32::from_rgb(255, 61, 61));
        visuals.widgets.active.bg_stroke =
            egui::Stroke::new(1.0, egui::Color32::from_rgb(255, 31, 31));
        visuals.selection.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 31, 31, 90);
        visuals.selection.stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(255, 61, 61));
        visuals.window_stroke = egui::Stroke::new(
            1.0,
            egui::Color32::from_rgba_unmultiplied(255, 255, 255, 20),
        );
        cc.egui_ctx.set_visuals(visuals);

        let tray = TrayController::new().ok();

        Self {
            config,
            handle: EdgeHandle::new(),
            drawer: DrawerPanel::new(),
            _tray: tray,
            was_focused: true,
        }
    }
}

impl eframe::App for GemDexApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(tray) = &self._tray {
            if let Some(action) = tray.poll_action() {
                match action {
                    system::tray::TrayAction::ResetPosition => {
                        self.config = GemDexConfig::default();
                        let _ = self.config.save();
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

        // Auto-hide drawer on focus loss (unless eyedropper is sampling).
        let focused = ctx.input(|i| i.focused);
        if self.was_focused && !focused && self.drawer.open && !self.drawer.sampling_color {
            self.drawer.close();
        }
        self.was_focused = focused;

        // Render slide-out acrylic drawer.
        self.drawer.show(ctx, &self.config);

        // Toggle drawer via handle interaction.
        if self.handle.show(ctx, &mut self.config) {
            self.drawer.toggle();
        }
    }
}
