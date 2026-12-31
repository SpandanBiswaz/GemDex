#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod system;
mod tools;
mod ui;

use config::{DockEdge, GemDexConfig};
use eframe::egui;
use system::tray::TrayController;
use ui::drawer::{DrawerPanel, DRAWER_HEIGHT, DRAWER_WIDTH};
use ui::handle::{
    compute_viewport_rect, monitor_size_logical, EdgeHandle, HandleEvent, HANDLE_COLLAPSED_W,
    HANDLE_LENGTH,
};

fn load_window_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../assets/gemdex-logo.png");
    let img = image::load_from_memory(bytes).ok()?;
    let resized = img
        .resize_exact(64, 64, image::imageops::FilterType::Lanczos3)
        .to_rgba8();
    Some(egui::IconData {
        width: resized.width(),
        height: resized.height(),
        rgba: resized.into_raw(),
    })
}

fn main() -> eframe::Result<()> {
    let config = GemDexConfig::load();
    #[cfg(debug_assertions)]
    if let Err(err) = system::startup::set_auto_launch(config.auto_launch) {
        eprintln!("[GemDex] Failed to sync auto-launch: {err}");
    }
    #[cfg(not(debug_assertions))]
    let _ = system::startup::set_auto_launch(config.auto_launch);

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("GemDex")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_taskbar(false)
        .with_resizable(false)
        .with_inner_size([HANDLE_COLLAPSED_W, HANDLE_LENGTH]);

    if let Some(icon) = load_window_icon() {
        viewport = viewport.with_icon(icon);
    }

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

#[cfg(windows)]
#[repr(C)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

#[cfg(windows)]
#[repr(C)]
struct ITaskbarListVtbl {
    query_interface: usize,
    add_ref: usize,
    release: unsafe extern "system" fn(this: *mut ITaskbarList) -> u32,
    hr_init: unsafe extern "system" fn(this: *mut ITaskbarList) -> i32,
    add_tab: usize,
    delete_tab: unsafe extern "system" fn(this: *mut ITaskbarList, hwnd: *mut core::ffi::c_void) -> i32,
    activate_tab: usize,
    set_active_alt: usize,
}

#[cfg(windows)]
#[repr(C)]
struct ITaskbarList {
    vtbl: *const ITaskbarListVtbl,
}

#[cfg(windows)]
#[link(name = "ole32")]
extern "system" {
    fn CoInitializeEx(pv_reserved: *mut core::ffi::c_void, dw_co_init: u32) -> i32;
    fn CoCreateInstance(
        rclsid: *const Guid,
        p_unk_outer: *mut core::ffi::c_void,
        dw_cls_context: u32,
        riid: *const Guid,
        ppv: *mut *mut core::ffi::c_void,
    ) -> i32;
}

/// Explicitly removes `hwnd` from the Windows 11 taskbar via `ITaskbarList::DeleteTab`.
#[cfg(windows)]
unsafe fn delete_taskbar_tab(hwnd: *mut core::ffi::c_void) {
    const CLSID_TASKBAR_LIST: Guid = Guid {
        data1: 0x56FD_F344,
        data2: 0xFD6D,
        data3: 0x11D0,
        data4: [0x95, 0x8A, 0x00, 0x60, 0x97, 0xC9, 0xA0, 0x90],
    };
    const IID_ITASKBAR_LIST: Guid = Guid {
        data1: 0x56FD_F342,
        data2: 0xFD6D,
        data3: 0x11D0,
        data4: [0x95, 0x8A, 0x00, 0x60, 0x97, 0xC9, 0xA0, 0x90],
    };
    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const CLSCTX_INPROC_SERVER: u32 = 0x1;

    let _ = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
    let mut ptr: *mut core::ffi::c_void = std::ptr::null_mut();
    let hr = CoCreateInstance(
        &CLSID_TASKBAR_LIST,
        std::ptr::null_mut(),
        CLSCTX_INPROC_SERVER,
        &IID_ITASKBAR_LIST,
        &mut ptr,
    );
    if hr >= 0 && !ptr.is_null() {
        let taskbar = ptr as *mut ITaskbarList;
        let vtbl = (*taskbar).vtbl;
        if ((*vtbl).hr_init)(taskbar) >= 0 {
            let _ = ((*vtbl).delete_tab)(taskbar, hwnd);
        }
        let _ = ((*vtbl).release)(taskbar);
    }
}

/// Explicitly strips `WS_EX_APPWINDOW`, sets `WS_EX_TOOLWINDOW`, triggers `SWP_FRAMECHANGED`,
/// and calls `ITaskbarList::DeleteTab` so Windows 11 never shows a taskbar button.
#[cfg(windows)]
fn apply_toolwindow_style<W: raw_window_handle::HasWindowHandle>(target: &W) {
    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowLongW, SetWindowPos, GWL_EXSTYLE, SWP_FRAMECHANGED, SWP_NOMOVE,
        SWP_NOSIZE, SWP_NOZORDER, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };

    if let Ok(handle) = target.window_handle() {
        if let RawWindowHandle::Win32(win32) = handle.as_raw() {
            let hwnd = win32.hwnd.get() as *mut core::ffi::c_void;
            unsafe {
                let style = GetWindowLongW(hwnd, GWL_EXSTYLE);
                let next = (style & !(WS_EX_APPWINDOW as i32)) | (WS_EX_TOOLWINDOW as i32);
                SetWindowLongW(hwnd, GWL_EXSTYLE, next);
                SetWindowPos(
                    hwnd,
                    std::ptr::null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED,
                );
                delete_taskbar_tab(hwnd);
            }
        }
    }
}

/// Positions the Win32 `HWND` directly in exact **physical pixels** so there is `0px` edge gap
/// on every DPI scale (100%, 125%, 150%) after open, collapse, or drag-snap.
#[cfg(windows)]
fn snap_hwnd_physical<W: raw_window_handle::HasWindowHandle>(
    target: &W,
    config: &GemDexConfig,
    logical_size: egui::Vec2,
    ppp: f32,
) -> Option<egui::Pos2> {
    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SetWindowPos, HWND_TOPMOST, SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE,
    };

    let handle = target.window_handle().ok()?;
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return None;
    };
    let hwnd = win32.hwnd.get() as *mut core::ffi::c_void;
    let scale = ppp.max(0.5_f32);

    unsafe {
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let phys_w = (logical_size.x * scale).round() as i32;
        let phys_h = (logical_size.y * scale).round() as i32;

        let (phys_x, phys_y) = match config.edge {
            DockEdge::Right => {
                let x = (screen_w - phys_w).max(0);
                let y = ((screen_h as f32 * config.offset) - phys_h as f32 * 0.5_f32)
                    .round()
                    .clamp(0.0_f32, (screen_h - phys_h).max(0) as f32) as i32;
                (x, y)
            }
            DockEdge::Left => {
                let y = ((screen_h as f32 * config.offset) - phys_h as f32 * 0.5_f32)
                    .round()
                    .clamp(0.0_f32, (screen_h - phys_h).max(0) as f32) as i32;
                (0, y)
            }
            DockEdge::Top => {
                let x = ((screen_w as f32 * config.offset) - phys_w as f32 * 0.5_f32)
                    .round()
                    .clamp(0.0_f32, (screen_w - phys_w).max(0) as f32) as i32;
                (x, 0)
            }
            DockEdge::Bottom => {
                let x = ((screen_w as f32 * config.offset) - phys_w as f32 * 0.5_f32)
                    .round()
                    .clamp(0.0_f32, (screen_w - phys_w).max(0) as f32) as i32;
                let y = (screen_h - phys_h).max(0);
                (x, y)
            }
        };

        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            phys_x,
            phys_y,
            phys_w,
            phys_h,
            SWP_NOACTIVATE,
        );

        Some(egui::pos2(phys_x as f32 / scale, phys_y as f32 / scale))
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
                // DWMWA_BORDER_COLOR = 34; DWMWA_COLOR_NONE = 0xFFFFFFFE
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
        let tint = Some((12, 12, 14, 200));
        if let Err(_err) = window_vibrancy::apply_acrylic(target, tint) {
            #[cfg(debug_assertions)]
            eprintln!("[GemDex] apply_acrylic failed: {_err:?}; falling back to apply_blur");
            if let Err(_blur_err) = window_vibrancy::apply_blur(target, tint) {
                #[cfg(debug_assertions)]
                eprintln!("[GemDex] apply_blur fallback failed: {_blur_err:?}");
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
    chrome_frames_remaining: u8,
    #[cfg(windows)]
    acrylic_active: bool,
}

impl GemDexApp {
    fn new(cc: &eframe::CreationContext<'_>, config: GemDexConfig) -> Self {
        install_system_fonts(&cc.egui_ctx);

        #[cfg(windows)]
        {
            apply_toolwindow_style(cc);
            set_acrylic_enabled(cc, false);
        }

        // High-contrast deep matte charcoal visuals matching Quit modal clarity.
        let subtle_border = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18);
        let popup_border = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 32);
        let deep_input = egui::Color32::from_rgba_unmultiplied(24, 24, 28, 220);
        let ctrl_fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 26);
        let ctrl_hover = egui::Color32::from_rgba_unmultiplied(255, 255, 255, 42);
        let focus_ring = egui::Color32::from_rgba_unmultiplied(255, 31, 31, 180);

        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = egui::Color32::from_rgb(24, 24, 27);
        visuals.window_stroke = egui::Stroke::new(1.0_f32, popup_border);
        visuals.window_rounding = egui::Rounding::same(6.0_f32);
        visuals.menu_rounding = egui::Rounding::same(6.0_f32);
        visuals.panel_fill = egui::Color32::TRANSPARENT;
        visuals.extreme_bg_color = deep_input;
        visuals.override_text_color = Some(egui::Color32::from_rgb(244, 244, 245));

        visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, subtle_border);
        visuals.widgets.inactive.bg_fill = ctrl_fill;
        visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, subtle_border);
        visuals.widgets.inactive.rounding = egui::Rounding::same(4.0_f32);
        visuals.widgets.hovered.bg_fill = ctrl_hover;
        visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, popup_border);
        visuals.widgets.hovered.rounding = egui::Rounding::same(4.0_f32);
        visuals.widgets.active.bg_fill = ctrl_hover;
        visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, focus_ring);
        visuals.widgets.active.rounding = egui::Rounding::same(4.0_f32);
        visuals.widgets.open.bg_fill = egui::Color32::from_rgb(24, 24, 27);
        visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0_f32, popup_border);
        visuals.widgets.open.rounding = egui::Rounding::same(4.0_f32);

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
            chrome_frames_remaining: 3,
            #[cfg(windows)]
            acrylic_active: false,
        }
    }

    fn apply_dock_geometry(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let screen = monitor_size_logical(ctx);
        let eased = self.drawer.eased_progress();
        let (target_pos, target_size) =
            compute_viewport_rect(&self.config, screen, eased, DRAWER_WIDTH, DRAWER_HEIGHT);

        #[cfg(windows)]
        {
            if let Some(logical_pos) =
                snap_hwnd_physical(frame, &self.config, target_size, ctx.pixels_per_point())
            {
                self.last_pos = logical_pos;
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(target_size));
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(target_pos));
                self.last_pos = target_pos;
            }
        }
        #[cfg(not(windows))]
        {
            let _ = frame;
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(target_size));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(target_pos));
            self.last_pos = target_pos;
        }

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
        if self.chrome_frames_remaining > 0 {
            apply_toolwindow_style(frame);
            if !self.drawer.open {
                set_acrylic_enabled(frame, false);
            }
            self.chrome_frames_remaining -= 1;
            ctx.request_repaint();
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

        if self.drawer.request_quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        let animation_just_finished = self.drawer.tick(ctx);

        // Toggle DWM Acrylic ONLY while open; clear immediately on collapse to avoid empty blur flash.
        #[cfg(windows)]
        {
            let should_acrylic = self.drawer.open;
            if should_acrylic != self.acrylic_active || (animation_just_finished && should_acrylic) {
                set_acrylic_enabled(frame, should_acrylic);
                self.acrylic_active = should_acrylic;
            }
        }
        #[cfg(not(windows))]
        let _ = animation_just_finished;

        // Auto-hide drawer on focus loss (skip while dragging, sampling, or modal open).
        let focused = ctx.input(|i| i.focused);
        if self.was_focused
            && !focused
            && self.drawer.open
            && !self.drawer.sampling_color
            && !self.drawer.has_modal_open()
            && !self.handle.is_dragging()
        {
            self.drawer.close();
            self.needs_viewport_sync = true;
        }
        self.was_focused = focused;

        // Exact physical-pixel positioning on initial placement, snap, collapse, or active animation.
        if !self.handle.is_dragging()
            && (!self.placed_once
                || self.needs_viewport_sync
                || self.drawer.is_animating()
                || animation_just_finished)
        {
            self.apply_dock_geometry(ctx, frame);
        }

        let eased = self.drawer.eased_progress();
        self.drawer.show(ctx, &self.config, eased);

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
