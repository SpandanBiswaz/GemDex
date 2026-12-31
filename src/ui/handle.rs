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

/// Returns the exact primary monitor size in logical points for `0px` flush edge anchoring.
pub fn monitor_size_logical(ctx: &egui::Context) -> egui::Vec2 {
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

    if let Some(sz) = ctx.input(|i| i.viewport().monitor_size) {
        if sz.x > 100.0_f32 && sz.y > 100.0_f32 {
            return sz;
        }
    }

    egui::vec2(1920.0_f32, 1080.0_f32)
}

/// Snaps a window center point to the nearest screen edge with offset clamped to `0.08..=0.92`.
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

/// Active handle strip thickness (`20px` collapsed, `14px` integrated when open).
pub fn active_strip_thickness(eased: f32) -> f32 {
    HANDLE_COLLAPSED_W + (HANDLE_OPEN_STRIP - HANDLE_COLLAPSED_W) * eased.clamp(0.0_f32, 1.0_f32)
}

/// Computes the exact `0px`-flush viewport `(outer_pos, inner_size)` for the docked edge.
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
    hover_t: f32,
    pointer_down: bool,
    did_drag: bool,
    drag_start_cursor: Option<egui::Pos2>,
    grab_offset: Option<egui::Vec2>,
    last_drag_pos: Option<egui::Pos2>,
}

impl EdgeHandle {
    pub fn new() -> Self {
        Self {
            hovered: false,
            hover_t: 0.0_f32,
            pointer_down: false,
            did_drag: false,
            drag_start_cursor: None,
            grab_offset: None,
            last_drag_pos: None,
        }
    }

    pub fn is_dragging(&self) -> bool {
        self.did_drag
    }

    pub fn local_rect(edge: DockEdge, viewport: egui::Rect, eased: f32) -> egui::Rect {
        let is_open = eased > 0.02_f32;
        let strip = active_strip_thickness(eased);
        match edge {
            DockEdge::Right => egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(
                    strip,
                    if is_open {
                        viewport.height()
                    } else {
                        HANDLE_LENGTH.min(viewport.height())
                    },
                ),
            ),
            DockEdge::Left => egui::Rect::from_min_size(
                egui::pos2((viewport.width() - strip).max(0.0_f32), 0.0_f32),
                egui::vec2(
                    strip,
                    if is_open {
                        viewport.height()
                    } else {
                        HANDLE_LENGTH.min(viewport.height())
                    },
                ),
            ),
            DockEdge::Top => egui::Rect::from_min_size(
                egui::pos2(0.0_f32, (viewport.height() - strip).max(0.0_f32)),
                egui::vec2(
                    if is_open {
                        viewport.width()
                    } else {
                        HANDLE_LENGTH.min(viewport.width())
                    },
                    strip,
                ),
            ),
            DockEdge::Bottom => egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(
                    if is_open {
                        viewport.width()
                    } else {
                        HANDLE_LENGTH.min(viewport.width())
                    },
                    strip,
                ),
            ),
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

        // Smooth hover opacity lerp: 0.45 idle -> 1.0 hover/drag
        let target_h = if self.hovered || self.did_drag || drawer_open {
            1.0_f32
        } else {
            0.0_f32
        };
        let dt = ctx.input(|i| i.unstable_dt).min(0.05_f32);
        let prev_h = self.hover_t;
        self.hover_t += (target_h - self.hover_t) * (dt * 14.0_f32).min(1.0_f32);
        if (self.hover_t - target_h).abs() < 0.01_f32 {
            self.hover_t = target_h;
        }
        if (self.hover_t - prev_h).abs() > 0.001_f32 {
            ctx.request_repaint();
        }

        if sense_resp.is_pointer_button_down_on() && !self.pointer_down {
            self.pointer_down = true;
            self.did_drag = false;
            if let Some(cur) = cursor_screen_pos(ppp) {
                self.drag_start_cursor = Some(cur);
                self.grab_offset = Some(cur - current_outer_pos);
                self.last_drag_pos = Some(current_outer_pos);
            } else {
                self.drag_start_cursor = ctx.input(|i| i.pointer.interact_pos());
                self.grab_offset = None;
                self.last_drag_pos = Some(current_outer_pos);
            }
        }

        if self.pointer_down {
            let primary_still_down = ctx.input(|i| i.pointer.primary_down());
            if primary_still_down {
                if let (Some(cur), Some(start)) = (cursor_screen_pos(ppp), self.drag_start_cursor) {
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
                // Reset all drag flags immediately so the next click always works.
                let was_drag = self.did_drag;
                let final_pos = self.last_drag_pos.unwrap_or(current_outer_pos);
                self.pointer_down = false;
                self.did_drag = false;
                self.drag_start_cursor = None;
                self.grab_offset = None;
                self.last_drag_pos = None;

                if was_drag {
                    let center = final_pos + viewport.size() * 0.5_f32;
                    let (edge, offset) = snap_to_nearest_edge(center, screen);
                    config.edge = edge;
                    config.offset = offset;
                    let _ = config.save();
                    event = HandleEvent::Snapped;
                } else {
                    event = HandleEvent::ToggleDrawer;
                }
            }
        }

        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("gemdex_edge_handle_paint"),
        ));

        let is_open = eased > 0.02_f32;
        if is_open {
            let bg = if self.hovered {
                egui::Color32::from_rgba_unmultiplied(30, 30, 34, 215)
            } else {
                egui::Color32::from_rgba_unmultiplied(16, 16, 18, 180)
            };
            let r = 8.0_f32;
            let rounding = match config.edge {
                DockEdge::Right => egui::Rounding { nw: r, ne: 0.0_f32, sw: r, se: 0.0_f32 },
                DockEdge::Left => egui::Rounding { nw: 0.0_f32, ne: r, sw: 0.0_f32, se: r },
                DockEdge::Top => egui::Rounding { nw: 0.0_f32, ne: 0.0_f32, sw: r, se: r },
                DockEdge::Bottom => egui::Rounding { nw: r, ne: r, sw: 0.0_f32, se: 0.0_f32 },
            };
            painter.rect_filled(rect, rounding, bg);
            let div = egui::Stroke::new(1.0_f32, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18));
            match config.edge {
                DockEdge::Right => painter.line_segment([rect.right_top(), rect.right_bottom()], div),
                DockEdge::Left => painter.line_segment([rect.left_top(), rect.left_bottom()], div),
                DockEdge::Top => painter.line_segment([rect.left_top(), rect.right_top()], div),
                DockEdge::Bottom => painter.line_segment([rect.left_bottom(), rect.right_bottom()], div),
            };
        } else {
            // Single clean rounded pill — opacity smoothly lerps 0.45 -> 1.0 on hover
            let opacity = 0.45_f32 + 0.55_f32 * self.hover_t;
            let r = 8.0_f32;
            let rounding = match config.edge {
                DockEdge::Right => egui::Rounding { nw: r, ne: 0.0_f32, sw: r, se: 0.0_f32 },
                DockEdge::Left => egui::Rounding { nw: 0.0_f32, ne: r, sw: 0.0_f32, se: r },
                DockEdge::Top => egui::Rounding { nw: 0.0_f32, ne: 0.0_f32, sw: r, se: r },
                DockEdge::Bottom => egui::Rounding { nw: r, ne: r, sw: 0.0_f32, se: 0.0_f32 },
            };
            let bg = egui::Color32::from_rgba_unmultiplied(
                20,
                20,
                24,
                (235.0_f32 * opacity).round() as u8,
            );
            let border_r = (255.0_f32) as u8;
            let border_g = (255.0_f32 - 194.0_f32 * self.hover_t).round() as u8;
            let border_b = (255.0_f32 - 194.0_f32 * self.hover_t).round() as u8;
            let border_a = (30.0_f32 + 160.0_f32 * self.hover_t).round() as u8;
            let border = egui::Color32::from_rgba_unmultiplied(border_r, border_g, border_b, border_a);
            painter.rect_filled(rect, rounding, bg);
            painter.rect_stroke(
                rect.shrink(0.5_f32),
                rounding,
                egui::Stroke::new(1.0_f32, border),
            );
        }

        // Dead-center crisp 5×9px vector chevron with subtle #FF3D3D hover glow
        let glow_t = if is_open { 0.0_f32 } else { self.hover_t };
        let arrow_col = egui::Color32::from_rgb(
            (161.0_f32 + (255.0_f32 - 161.0_f32) * glow_t).round() as u8,
            (161.0_f32 + (61.0_f32 - 161.0_f32) * glow_t).round() as u8,
            (170.0_f32 + (61.0_f32 - 170.0_f32) * glow_t).round() as u8,
        );
        let c = rect.center();
        let hw = 2.5_f32;
        let hh = 4.5_f32;
        if glow_t > 0.1_f32 && !is_open {
            let glow_stroke = egui::Stroke::new(
                4.0_f32,
                egui::Color32::from_rgba_unmultiplied(255, 61, 61, (48.0_f32 * glow_t).round() as u8),
            );
            let pts_glow = match config.edge {
                DockEdge::Right => [
                    egui::pos2(c.x + hw, c.y - hh),
                    egui::pos2(c.x - hw, c.y),
                    egui::pos2(c.x + hw, c.y + hh),
                ],
                DockEdge::Left => [
                    egui::pos2(c.x - hw, c.y - hh),
                    egui::pos2(c.x + hw, c.y),
                    egui::pos2(c.x - hw, c.y + hh),
                ],
                DockEdge::Top => [
                    egui::pos2(c.x - hh, c.y - hw),
                    egui::pos2(c.x, c.y + hw),
                    egui::pos2(c.x + hh, c.y - hw),
                ],
                DockEdge::Bottom => [
                    egui::pos2(c.x - hh, c.y + hw),
                    egui::pos2(c.x, c.y - hw),
                    egui::pos2(c.x + hh, c.y + hw),
                ],
            };
            painter.line_segment([pts_glow[0], pts_glow[1]], glow_stroke);
            painter.line_segment([pts_glow[1], pts_glow[2]], glow_stroke);
        }
        let arrow_stroke = egui::Stroke::new(1.5_f32, arrow_col);
        let pts = match (config.edge, drawer_open) {
            (DockEdge::Right, false) | (DockEdge::Left, true) => [
                egui::pos2(c.x + hw, c.y - hh),
                egui::pos2(c.x - hw, c.y),
                egui::pos2(c.x + hw, c.y + hh),
            ],
            (DockEdge::Right, true) | (DockEdge::Left, false) => [
                egui::pos2(c.x - hw, c.y - hh),
                egui::pos2(c.x + hw, c.y),
                egui::pos2(c.x - hw, c.y + hh),
            ],
            (DockEdge::Top, false) | (DockEdge::Bottom, true) => [
                egui::pos2(c.x - hh, c.y - hw),
                egui::pos2(c.x, c.y + hw),
                egui::pos2(c.x + hh, c.y - hw),
            ],
            (DockEdge::Top, true) | (DockEdge::Bottom, false) => [
                egui::pos2(c.x - hh, c.y + hw),
                egui::pos2(c.x, c.y - hw),
                egui::pos2(c.x + hh, c.y + hw),
            ],
        };
        painter.line_segment([pts[0], pts[1]], arrow_stroke);
        painter.line_segment([pts[1], pts[2]], arrow_stroke);

        event
    }
}
