use crate::config::{DockEdge, GemDexConfig};
use eframe::egui;

pub const HANDLE_COLLAPSED_W: f32 = 20.0_f32;
pub const HANDLE_OPEN_STRIP: f32 = 14.0_f32;
pub const HANDLE_LENGTH: f32 = 64.0_f32;
const DRAG_THRESHOLD_PX: f32 = 5.0_f32;

/// Queries the screen cursor position in logical points (`pixels_per_point`).
#[cfg(windows)]
pub fn cursor_screen_pos(ppp: f32) -> Option<egui::Pos2> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;

    unsafe {
        let mut pt = POINT { x: 0, y: 0 };
        if GetCursorPos(&mut pt) == 0 {
            return None;
        }
        let scale = ppp.max(0.5_f32);
        Some(egui::pos2(pt.x as f32 / scale, pt.y as f32 / scale))
    }
}

#[cfg(not(windows))]
pub fn cursor_screen_pos(_ppp: f32) -> Option<egui::Pos2> {
    None
}

/// Returns the primary monitor size in logical points.
pub fn monitor_size_logical(ctx: &egui::Context) -> egui::Vec2 {
    if let Some(sz) = ctx.input(|i| i.viewport().monitor_size) {
        if sz.x > 100.0_f32 && sz.y > 100.0_f32 {
            return sz;
        }
    }

    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
        };
        let ppp = ctx.pixels_per_point().max(0.5_f32);
        let w = unsafe { GetSystemMetrics(SM_CXSCREEN) } as f32 / ppp;
        let h = unsafe { GetSystemMetrics(SM_CYSCREEN) } as f32 / ppp;
        if w > 100.0_f32 && h > 100.0_f32 {
            return egui::vec2(w, h);
        }
    }

    egui::vec2(1920.0_f32, 1080.0_f32)
}

/// Snap a window center point to the nearest screen edge with offset clamped to `0.08..=0.92`.
pub fn snap_to_nearest_edge(center: egui::Pos2, screen: egui::Vec2) -> (DockEdge, f32) {
    let d_left = center.x.abs();
    let d_right = (screen.x - center.x).abs();
    let d_top = center.y.abs();
    let d_bottom = (screen.y - center.y).abs();

    let min_d = d_left.min(d_right).min(d_top).min(d_bottom);
    let rel_x = (center.x / screen.x.max(1.0_f32)).clamp(0.08_f32, 0.92_f32);
    let rel_y = (center.y / screen.y.max(1.0_f32)).clamp(0.08_f32, 0.92_f32);

    if (min_d - d_right).abs() < f32::EPSILON {
        (DockEdge::Right, rel_y)
    } else if (min_d - d_left).abs() < f32::EPSILON {
        (DockEdge::Left, rel_y)
    } else if (min_d - d_top).abs() < f32::EPSILON {
        (DockEdge::Top, rel_x)
    } else {
        (DockEdge::Bottom, rel_x)
    }
}

/// Returns the active handle strip thickness (`20px` collapsed, `14px` integrated when open).
pub fn active_strip_thickness(eased: f32) -> f32 {
    HANDLE_COLLAPSED_W + (HANDLE_OPEN_STRIP - HANDLE_COLLAPSED_W) * eased.clamp(0.0_f32, 1.0_f32)
}

/// Computes the exact flush viewport `(outer_pos, inner_size)` for the docked edge.
pub fn compute_viewport_rect(
    config: &GemDexConfig,
    screen: egui::Vec2,
    eased: f32,
    drawer_w: f32,
    drawer_h: f32,
) -> (egui::Pos2, egui::Vec2) {
    let t = eased.clamp(0.0_f32, 1.0_f32);
    let strip = active_strip_thickness(t);
    match config.edge {
        DockEdge::Right => {
            let win_w = strip + drawer_w * t;
            let win_h = HANDLE_LENGTH + (drawer_h - HANDLE_LENGTH) * t;
            let x = (screen.x - win_w).max(0.0_f32);
            let max_y = (screen.y - win_h).max(0.0_f32);
            let y = (screen.y * config.offset - win_h * 0.5_f32).clamp(0.0_f32, max_y);
            (egui::pos2(x, y), egui::vec2(win_w, win_h))
        }
        DockEdge::Left => {
            let win_w = strip + drawer_w * t;
            let win_h = HANDLE_LENGTH + (drawer_h - HANDLE_LENGTH) * t;
            let max_y = (screen.y - win_h).max(0.0_f32);
            let y = (screen.y * config.offset - win_h * 0.5_f32).clamp(0.0_f32, max_y);
            (egui::pos2(0.0_f32, y), egui::vec2(win_w, win_h))
        }
        DockEdge::Top => {
            let win_w = HANDLE_LENGTH + (drawer_w - HANDLE_LENGTH) * t;
            let win_h = strip + drawer_h * t;
            let max_x = (screen.x - win_w).max(0.0_f32);
            let x = (screen.x * config.offset - win_w * 0.5_f32).clamp(0.0_f32, max_x);
            (egui::pos2(x, 0.0_f32), egui::vec2(win_w, win_h))
        }
        DockEdge::Bottom => {
            let win_w = HANDLE_LENGTH + (drawer_w - HANDLE_LENGTH) * t;
            let win_h = strip + drawer_h * t;
            let max_x = (screen.x - win_w).max(0.0_f32);
            let x = (screen.x * config.offset - win_w * 0.5_f32).clamp(0.0_f32, max_x);
            let y = (screen.y - win_h).max(0.0_f32);
            (egui::pos2(x, y), egui::vec2(win_w, win_h))
        }
    }
}

pub enum HandleEvent {
    None,
    ToggleDrawer,
    Snapped,
}

/// Native flush edge handle pill (`20×64` collapsed, `14px` integrated strip when open).
pub struct EdgeHandle {
    hovered: bool,
    pointer_down: bool,
    did_drag: bool,
    drag_start_pos: Option<egui::Pos2>,
    grab_offset: Option<egui::Vec2>,
    last_drag_pos: Option<egui::Pos2>,
}

impl EdgeHandle {
    pub fn new() -> Self {
        Self {
            hovered: false,
            pointer_down: false,
            did_drag: false,
            drag_start_pos: None,
            grab_offset: None,
            last_drag_pos: None,
        }
    }

    pub fn is_dragging(&self) -> bool {
        self.did_drag
    }

    /// Computes the handle strip rect inside the current viewport.
    pub fn local_rect(edge: DockEdge, viewport: egui::Rect, eased: f32) -> egui::Rect {
        let is_open = eased > 0.02_f32;
        let strip = active_strip_thickness(eased);
        match edge {
            DockEdge::Right => {
                if is_open {
                    egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(strip, viewport.height()),
                    )
                } else {
                    egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(strip, HANDLE_LENGTH.min(viewport.height())),
                    )
                }
            }
            DockEdge::Left => {
                let x = (viewport.width() - strip).max(0.0_f32);
                if is_open {
                    egui::Rect::from_min_size(
                        egui::pos2(x, 0.0_f32),
                        egui::vec2(strip, viewport.height()),
                    )
                } else {
                    egui::Rect::from_min_size(
                        egui::pos2(x, 0.0_f32),
                        egui::vec2(strip, HANDLE_LENGTH.min(viewport.height())),
                    )
                }
            }
            DockEdge::Top => {
                let y = (viewport.height() - strip).max(0.0_f32);
                if is_open {
                    egui::Rect::from_min_size(
                        egui::pos2(0.0_f32, y),
                        egui::vec2(viewport.width(), strip),
                    )
                } else {
                    egui::Rect::from_min_size(
                        egui::pos2(0.0_f32, y),
                        egui::vec2(HANDLE_LENGTH.min(viewport.width()), strip),
                    )
                }
            }
            DockEdge::Bottom => {
                if is_open {
                    egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(viewport.width(), strip),
                    )
                } else {
                    egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(HANDLE_LENGTH.min(viewport.width()), strip),
                    )
                }
            }
        }
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        config: &mut GemDexConfig,
        drawer_open: bool,
        eased: f32,
        current_outer_pos: egui::Pos2,
    ) -> HandleEvent {
        let mut event = HandleEvent::None;
        let viewport = ctx.screen_rect();
        let rect = Self::local_rect(config.edge, viewport, eased);
        let screen = monitor_size_logical(ctx);
        let ppp = ctx.pixels_per_point();

        let id = egui::Id::new("gemdex_edge_handle_area");
        let sense_resp = egui::Area::new(id)
            .order(egui::Order::Foreground)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                egui::Frame::none()
                    .show(ui, |ui| {
                        let (_, r) =
                            ui.allocate_exact_size(rect.size(), egui::Sense::click_and_drag());
                        r
                    })
                    .inner
            })
            .inner;

        self.hovered = sense_resp.hovered();

        if sense_resp.is_pointer_button_down_on() && !self.pointer_down {
            self.pointer_down = true;
            self.did_drag = false;
            if let Some(cur) = cursor_screen_pos(ppp) {
                self.drag_start_pos = Some(cur);
                self.grab_offset = Some(cur - current_outer_pos);
                self.last_drag_pos = Some(current_outer_pos);
            } else {
                self.drag_start_pos = ctx.input(|i| i.pointer.interact_pos());
                self.grab_offset = None;
                self.last_drag_pos = Some(current_outer_pos);
            }
        }

        if self.pointer_down {
            let primary_still_down = ctx.input(|i| i.pointer.primary_down());
            if primary_still_down {
                if let (Some(cur), Some(start)) = (cursor_screen_pos(ppp), self.drag_start_pos) {
                    if !self.did_drag && (cur - start).length() > DRAG_THRESHOLD_PX {
                        self.did_drag = true;
                    }
                    if self.did_drag {
                        let grab = self.grab_offset.unwrap_or(egui::Vec2::ZERO);
                        let next_pos = egui::pos2(
                            (cur.x - grab.x)
                                .clamp(0.0_f32, (screen.x - viewport.width()).max(0.0_f32)),
                            (cur.y - grab.y)
                                .clamp(0.0_f32, (screen.y - viewport.height()).max(0.0_f32)),
                        );
                        self.last_drag_pos = Some(next_pos);
                        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(next_pos));
                        ctx.request_repaint();
                    }
                }
            } else {
                if self.did_drag {
                    let final_pos = self.last_drag_pos.unwrap_or(current_outer_pos);
                    let center = final_pos + viewport.size() * 0.5_f32;
                    let (edge, offset) = snap_to_nearest_edge(center, screen);
                    config.edge = edge;
                    config.offset = offset;
                    let _ = config.save();
                    event = HandleEvent::Snapped;
                } else {
                    event = HandleEvent::ToggleDrawer;
                }
                self.pointer_down = false;
                self.did_drag = false;
                self.drag_start_pos = None;
                self.grab_offset = None;
                self.last_drag_pos = None;
            }
        }

        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("gemdex_edge_handle_paint"),
        ));

        let is_open = eased > 0.02_f32;
        if is_open {
            // Integrated 14px flush collapse strip matching drawer glass
            let bg = if self.hovered {
                egui::Color32::from_rgba_unmultiplied(30, 30, 34, 210)
            } else {
                egui::Color32::from_rgba_unmultiplied(16, 16, 18, 184)
            };
            let r = 8.0_f32;
            let rounding = match config.edge {
                DockEdge::Right => egui::Rounding { nw: r, ne: 0.0_f32, sw: r, se: 0.0_f32 },
                DockEdge::Left => egui::Rounding { nw: 0.0_f32, ne: r, sw: 0.0_f32, se: r },
                DockEdge::Top => egui::Rounding { nw: 0.0_f32, ne: 0.0_f32, sw: r, se: r },
                DockEdge::Bottom => egui::Rounding { nw: r, ne: r, sw: 0.0_f32, se: 0.0_f32 },
            };
            painter.rect_filled(rect, rounding, bg);
            // Faint divider separating strip from drawer content
            let div = egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18));
            match config.edge {
                DockEdge::Right => painter.line_segment([rect.right_top(), rect.right_bottom()], div),
                DockEdge::Left => painter.line_segment([rect.left_top(), rect.left_bottom()], div),
                DockEdge::Top => painter.line_segment([rect.left_top(), rect.right_top()], div),
                DockEdge::Bottom => painter.line_segment([rect.left_bottom(), rect.right_bottom()], div),
            };
        } else {
            // Collapsed 20x64 pill — NO apply_acrylic behind it, zero square halo
            let bg = if self.hovered || self.did_drag {
                egui::Color32::from_rgba_unmultiplied(24, 24, 27, 235)
            } else {
                egui::Color32::from_rgba_unmultiplied(18, 18, 20, 110)
            };
            let border = if self.hovered || self.did_drag {
                egui::Color32::from_rgba_unmultiplied(255, 61, 61, 180)
            } else {
                egui::Color32::from_rgba_unmultiplied(255, 255, 255, 36)
            };
            let r = 8.0_f32;
            let rounding = match config.edge {
                DockEdge::Right => egui::Rounding { nw: r, ne: 0.0_f32, sw: r, se: 0.0_f32 },
                DockEdge::Left => egui::Rounding { nw: 0.0_f32, ne: r, sw: 0.0_f32, se: r },
                DockEdge::Top => egui::Rounding { nw: 0.0_f32, ne: 0.0_f32, sw: r, se: r },
                DockEdge::Bottom => egui::Rounding { nw: r, ne: r, sw: 0.0_f32, se: 0.0_f32 },
            };
            let pill = rect.shrink(0.5_f32);
            painter.rect_filled(pill, rounding, bg);
            painter.rect_stroke(pill, rounding, egui::Stroke::new(1.0_f32, border));
        }

        // Crisp chevron indicator centered in the handle
        let arrow_col = if self.hovered || self.did_drag {
            egui::Color32::from_rgb(255, 61, 61)
        } else if drawer_open {
            egui::Color32::from_rgb(161, 161, 170)
        } else {
            egui::Color32::from_rgba_unmultiplied(244, 244, 245, 130)
        };
        let c = rect.center();
        let d = if is_open { 3.0_f32 } else { 3.8_f32 };
        let arrow_stroke = egui::Stroke::new(1.5_f32, arrow_col);
        let pts = match (config.edge, drawer_open) {
            (DockEdge::Right, false) | (DockEdge::Left, true) => [
                egui::pos2(c.x + d * 0.45_f32, c.y - d),
                egui::pos2(c.x - d * 0.55_f32, c.y),
                egui::pos2(c.x + d * 0.45_f32, c.y + d),
            ],
            (DockEdge::Right, true) | (DockEdge::Left, false) => [
                egui::pos2(c.x - d * 0.45_f32, c.y - d),
                egui::pos2(c.x + d * 0.55_f32, c.y),
                egui::pos2(c.x - d * 0.45_f32, c.y + d),
            ],
            (DockEdge::Top, false) | (DockEdge::Bottom, true) => [
                egui::pos2(c.x - d, c.y - d * 0.45_f32),
                egui::pos2(c.x, c.y + d * 0.55_f32),
                egui::pos2(c.x + d, c.y - d * 0.45_f32),
            ],
            (DockEdge::Top, true) | (DockEdge::Bottom, false) => [
                egui::pos2(c.x - d, c.y + d * 0.45_f32),
                egui::pos2(c.x, c.y - d * 0.55_f32),
                egui::pos2(c.x + d, c.y + d * 0.45_f32),
            ],
        };
        painter.line_segment([pts[0], pts[1]], arrow_stroke);
        painter.line_segment([pts[1], pts[2]], arrow_stroke);

        event
    }
}
