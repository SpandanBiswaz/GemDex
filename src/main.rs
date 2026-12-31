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
    compute_viewport_rect, monitor_size_logical, EdgeHandle, HandleEvent, HANDLE_COLLAPSED_W,
    HANDLE_LENGTH,
};

fn main() -> eframe::Result<()> {
    let config = GemDexConfig::load();
    if config.auto_launch {
        let _ = system::startup::set_auto_launch(true);
    }

    let viewport = egui::ViewportBuilder::default()
        .with_title("GemDex")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_taskbar(false)
        .with_resizable(false)
        .with_inner_size([HANDLE_COLLAPSED_W, HANDLE_LENGTH]);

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

/// Appends Windows system fallback fonts so Hebrew, Arabic, Indic, Cyrillic, and Greek render cleanly.
fn install_system_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidates = [
        ("segoeui", r"C:\Windows\Fonts\segoeui.ttf", true, true),
        ("consola", r"C:\Windows\Fonts\consola.ttf", false, true),
        ("arial", r"C:\Windows\Fonts\arial.ttf", true, true),
        ("nirmala", r"C:\Windows\Fonts\Nirmala.ttf", true, true),
    ];

    for (name, path, add_prop, add_mono) in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.to_owned(), egui::FontData::from_owned(bytes));
            if add_prop {
                if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                    if name == "segoeui" {
                        fam.insert(0, name.to_owned());
                    } else {
                        fam.push(name.to_owned());
                    }
                }
            }
            if add_mono {
                if let Some(fam) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                    if name == "consola" {
                        fam.insert(0, name.to_owned());
                    } else {
                        fam.push(name.to_owned());
                    }
                }
            }
        }
    }

    ctx.set_fonts(fonts);
}

#[cfg(windows)]
#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: *mut core::ffi::c_void,
        dw_attribute: u32,
        pv_attribute: *const core::ffi::c_void,
        cb_attribute: u32,
    ) -> i32;
}

/// Strips `WS_EX_APPWINDOW`, sets `WS_EX_TOOLWINDOW`, triggers `SWP_FRAMECHANGED`,
/// and enables Windows 11 native rounded corners (`DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND`).
#[cfg(windows)]
fn apply_native_window_chrome<W: raw_window_handle::HasWindowHandle>(target: &W) {
    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, SWP_FRAMECHANGED,
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };

    if let Ok(handle) = target.window_handle() {
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            let hwnd = win32.hwnd.get() as *mut core::ffi::c_void;
            unsafe {
                let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
                let next = (style & !(WS_EX_APPWINDOW as isize)) | (WS_EX_TOOLWINDOW as isize);
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, next);
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
                );

                // Start collapsed: DWMWCP_DONOTROUND + DWMWA_COLOR_NONE prevents ghost box.
                let corner_pref: u32 = 1;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    33,
                    (&corner_pref as *const u32).cast(),
                    std::mem::size_of::<u32>() as u32,
                );
                let border_none: u32 = 0xFFFF_FFFE;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    34,
                    (&border_none as *const u32).cast(),
                    std::mem::size_of::<u32>() as u32,
                );
            }
        }
    }
}

#[cfg(windows)]
fn set_dwm_corner_and_border<W: raw_window_handle::HasWindowHandle>(target: &W, rounded: bool) {
    use raw_window_handle::RawWindowHandle;
    if let Ok(handle) = target.window_handle() {
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            let hwnd = win32.hwnd.get() as *mut core::ffi::c_void;
            unsafe {
                // DWMWA_WINDOW_CORNER_PREFERENCE = 33; DWMWCP_DONOTROUND = 1, DWMWCP_ROUND = 2
                let corner_pref: u32 = if rounded { 2 } else { 1 };
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    33,
                    (&corner_pref as *const u32).cast(),
                    std::mem::size_of::<u32>() as u32,
                );
                // DWMWA_BORDER_COLOR = 34; DWMWA_COLOR_NONE = 0xFFFFFFFE (removes ghost border)
                let border_none: u32 = 0xFFFF_FFFE;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    34,
                    (&border_none as *const u32).cast(),
                    std::mem::size_of::<u32>() as u32,
                );
            }
        }
    }
}

#[cfg(windows)]
fn set_acrylic_enabled<W: raw_window_handle::HasWindowHandle>(target: &W, enable: bool) {
    set_dwm_corner_and_border(target, enable);
    if enable {
        let tint = Some((16, 16, 18, 184));
        if let Err(err) = window_vibrancy::apply_acrylic(target, tint) {
            eprintln!("[GemDex] apply_acrylic failed: {err:?}; falling back to apply_blur");
            if let Err(blur_err) = window_vibrancy::apply_blur(target, tint) {
                eprintln!("[GemDex] apply_blur fallback failed: {blur_err:?}");
            }
        }
    } else {
        let _ = window_vibrancy::clear_acrylic(target);
        let _ = window_vibrancy::clear_blur(target);
    }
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
    chrome_applied: bool,
    #[cfg(windows)]
    acrylic_active: bool,
}

impl GemDexApp {
    fn new(cc: &eframe::CreationContext<'_>, config: GemDexConfig) -> Self {
        install_system_fonts(&cc.egui_ctx);

        #[cfg(windows)]
        {
            apply_native_window_chrome(cc);
            // Start collapsed: NO apply_acrylic behind the 20x64 handle pill.
            set_acrylic_enabled(cc, false);
        }

        // Visual palette: opaque #18181B popups, subtle dividers, razor-red focus rings.
        let subtle_border = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18);
        let popup_border = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 28);
        let elevated = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 11);
        let elevated_hover = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 20);
        let focus_ring = egui::Color32::from_rgba_unmultiplied(255, 31, 31, 166);

        let mut visuals = egui::Visuals::dark();
        // 100% opaque #18181B popups/dropdowns so language menus never bleed through.
        visuals.window_fill = egui::Color32::from_rgb(24, 24, 27);
        visuals.window_stroke = egui::Stroke::new(1.0_f32, popup_border);
        visuals.window_rounding = egui::Rounding::same(6.0_f32);
        visuals.menu_rounding = egui::Rounding::same(6.0_f32);
        visuals.panel_fill = egui::Color32::TRANSPARENT;
        visuals.extreme_bg_color = elevated;
        visuals.override_text_color = Some(egui::Color32::from_rgb(244, 244, 245));

        visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, subtle_border);
        visuals.widgets.inactive.bg_fill = elevated;
        visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
        visuals.widgets.inactive.rounding = egui::Rounding::same(6.0_f32);
        visuals.widgets.hovered.bg_fill = elevated_hover;
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, popup_border);
        visuals.widgets.hovered.rounding = egui::Rounding::same(6.0_f32);
        visuals.widgets.active.bg_fill = elevated_hover;
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, focus_ring);
        visuals.widgets.active.rounding = egui::Rounding::same(6.0_f32);
        visuals.widgets.open.bg_fill = egui::Color32::from_rgb(24, 24, 27);
        visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0_f32, popup_border);
        visuals.widgets.open.rounding = egui::Rounding::same(6.0_f32);

        visuals.selection.bg_fill = egui::Color32::from_rgba_unmultiplied(255, 31, 31, 75);
        visuals.selection.stroke = egui::Stroke::new(1.0_f32, focus_ring);
        visuals.popup_shadow = egui::epaint::Shadow::NONE;
        visuals.window_shadow = egui::epaint::Shadow::NONE;
        cc.egui_ctx.set_visuals(visuals);

        let tray = TrayController::new(config.auto_launch).ok();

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
            chrome_applied: true,
            #[cfg(windows)]
            acrylic_active: false,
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
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32]
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        #[cfg(windows)]
        if !self.chrome_applied {
            apply_native_window_chrome(frame);
            self.chrome_applied = true;
        }

        if let Some(tray) = &self._tray {
            if let Some(action) = tray.poll_action() {
                match action {
                    system::tray::TrayAction::OpenDrawer => {
                        self.drawer.open = true;
                        self.needs_viewport_sync = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                        ctx.request_repaint();
                    }
                    system::tray::TrayAction::ResetPosition => {
                        self.config = GemDexConfig::default();
                        let _ = self.config.save();
                        self.needs_viewport_sync = true;
                    }
                    system::tray::TrayAction::ToggleStartup => {
                        let next = !self.config.auto_launch;
                        if system::startup::set_auto_launch(next).is_ok() {
                            self.config.auto_launch = next;
                            tray.set_startup_checked(next);
                            let _ = self.config.save();
                        }
                    }
                    system::tray::TrayAction::Quit => {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                }
            }
        }

        let animation_just_finished = self.drawer.tick(ctx);

        // Toggle DWM Acrylic ONLY when drawer is visible; clear completely when collapsed.
        #[cfg(windows)]
        {
            let should_acrylic = self.drawer.progress > 0.02_f32;
            if should_acrylic != self.acrylic_active || (animation_just_finished && should_acrylic) {
                set_acrylic_enabled(frame, should_acrylic);
                self.acrylic_active = should_acrylic;
            }
        }
        #[cfg(not(windows))]
        let _ = (frame, animation_just_finished);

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

        let eased = self.drawer.eased_progress();

        // Render drawer shell + active tool inside the non-handle area.
        self.drawer.show(ctx, &self.config, eased);

        // Render flush edge handle pill / integrated collapse strip.
        match self
            .handle
            .show(ctx, &mut self.config, self.drawer.open, eased, self.last_pos)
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
