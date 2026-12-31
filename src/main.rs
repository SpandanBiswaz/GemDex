#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod system;
mod tools;
mod ui;

use config::GemDexConfig;
use eframe::egui;
use system::tray::TrayController;
use ui::drawer::{DrawerPanel, DRAWER_HEIGHT, DRAWER_WIDTH};
use ui::handle::{
    compute_viewport_rect, monitor_size_logical, EdgeHandle, HandleEvent, HANDLE_LENGTH,
    HANDLE_THICKNESS,
};

fn main() -> eframe::Result<()> {
    let config = GemDexConfig::load();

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
fn apply_dwm_vibrancy<W: raw_window_handle::HasWindowHandle>(target: &W) -> bool {
    let tint = Some((16, 16, 18, 160));
    match window_vibrancy::apply_acrylic(target, tint) {
        Ok(()) => true,
        Err(err) => {
            eprintln!("[GemDex] apply_acrylic failed: {err:?}; falling back to apply_blur");
            match window_vibrancy::apply_blur(target, tint) {
                Ok(()) => true,
                Err(blur_err) => {
                    eprintln!("[GemDex] apply_blur fallback also failed: {blur_err:?}");
                    false
                }
            }
        }
    }
}

#[cfg(windows)]
fn apply_windows_effects(cc: &eframe::CreationContext<'_>) -> bool {
    let vibrancy_ok = apply_dwm_vibrancy(cc);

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

    vibrancy_ok
}

struct GemDexApp {
    config: GemDexConfig,
    handle: EdgeHandle,
    drawer: DrawerPanel,
    _tray: Option<TrayController>,
    was_focused: bool,
    placed_once: bool,
    needs_viewport_sync: bool,
    last_pos: egui::Pos2,
    #[cfg(windows)]
    vibrancy_applied: bool,
}

impl GemDexApp {
    fn new(cc: &eframe::CreationContext<'_>, config: GemDexConfig) -> Self {
        #[cfg(windows)]
        let vibrancy_applied = apply_windows_effects(cc);

        // Keep base surfaces transparent and tame egui's bright default button/dropdown outlines.
        let subtle_border = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 20);
        let hover_border = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 36);
        let translucent_ctrl = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 10);
        let translucent_hover = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18);

        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = egui::Color32::TRANSPARENT;
        visuals.panel_fill = egui::Color32::TRANSPARENT;
        visuals.extreme_bg_color = egui::Color32::from_rgba_unmultiplied(12, 12, 14, 155);
        visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, subtle_border);
        visuals.widgets.inactive.bg_fill = translucent_ctrl;
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, subtle_border);
        visuals.widgets.inactive.rounding = egui::Rounding::same(4.0_f32);
        visuals.widgets.hovered.bg_fill = translucent_hover;
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, hover_border);
        visuals.widgets.hovered.rounding = egui::Rounding::same(4.0_f32);
        visuals.widgets.active.bg_stroke =
            egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(255, 31, 31));
        visuals.widgets.active.rounding = egui::Rounding::same(4.0_f32);
        visuals.widgets.open.bg_fill = egui::Color32::from_rgba_unmultiplied(22, 22, 26, 215);
        visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0_f32, hover_border);
        visuals.widgets.open.rounding = egui::Rounding::same(4.0_f32);
        visuals.selection.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 31, 31, 70);
        visuals.selection.stroke = egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(255, 61, 61));
        visuals.window_stroke = egui::Stroke::new(1.0_f32, subtle_border);
        visuals.window_rounding = egui::Rounding::same(6.0_f32);
        visuals.menu_rounding = egui::Rounding::same(4.0_f32);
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
            placed_once: false,
            needs_viewport_sync: true,
            last_pos: egui::Pos2::ZERO,
            #[cfg(windows)]
            vibrancy_applied,
        }
    }

    fn apply_dock_geometry(&mut self, ctx: &egui::Context) {
        let screen = monitor_size_logical(ctx);
        let eased = self.drawer.eased_progress();
        let (target_pos, target_size) =
            compute_viewport_rect(&self.config, screen, eased, DRAWER_WIDTH, DRAWER_HEIGHT);

        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(target_size));
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(target_pos));
        self.last_pos = target_pos;
        self.placed_once = true;
        self.needs_viewport_sync = false;
    }
}

impl eframe::App for GemDexApp {
    /// Return fully transparent `[0, 0, 0, 0]` so Windows DWM Acrylic blur is never occluded.
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32]
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        #[cfg(windows)]
        if !self.vibrancy_applied {
            self.vibrancy_applied = apply_dwm_vibrancy(frame);
        }
        #[cfg(not(windows))]
        let _ = frame;

        if let Some(tray) = &self._tray {
            if let Some(action) = tray.poll_action() {
                match action {
                    system::tray::TrayAction::ResetPosition => {
                        self.config = GemDexConfig::default();
                        let _ = self.config.save();
                        self.needs_viewport_sync = true;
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
        let animation_just_finished = self.drawer.tick(ctx);

        // Auto-hide drawer on focus loss (skip while dragging or eyedropper is active).
        let focused = ctx.input(|i| i.focused);
        if self.was_focused
            && !focused
            && self.drawer.open
            && !self.drawer.sampling_color
            && !self.handle.is_dragging()
        {
            self.drawer.close();
            self.needs_viewport_sync = true;
        }
        self.was_focused = focused;

        // Only update OS viewport geometry on initial placement, snap, or active animation.
        if !self.handle.is_dragging()
            && (!self.placed_once || self.needs_viewport_sync || self.drawer.is_animating())
        {
            self.apply_dock_geometry(ctx);
        }

        // Re-apply DWM Acrylic once after an InnerSize animation finishes in case DWM dropped it.
        #[cfg(windows)]
        if animation_just_finished {
            self.vibrancy_applied = apply_dwm_vibrancy(frame);
        }
        #[cfg(not(windows))]
        let _ = animation_just_finished;

        // Render translucent drawer flush against the outer screen edge.
        self.drawer.show(ctx, &self.config);

        // Render seamless handle pill & handle click vs. drag-to-snap cleanly.
        match self
            .handle
            .show(ctx, &mut self.config, self.drawer.open, self.last_pos)
        {
            HandleEvent::ToggleDrawer => {
                self.drawer.toggle();
                self.needs_viewport_sync = true;
                ctx.request_repaint();
            }
            HandleEvent::Snapped => {
                self.needs_viewport_sync = true;
                ctx.request_repaint();
            }
            HandleEvent::None => {}
        }
    }
}
