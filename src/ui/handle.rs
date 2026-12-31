use crate::config::{DockEdge, GemDexConfig};
use eframe::egui;

pub const HANDLE_THICKNESS: f32 = 22.0_f32;
pub const HANDLE_LENGTH: f32 = 64.0_f32;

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

/// Computes the exact flush viewport `(outer_pos, inner_size)` for the docked edge.
pub fn compute_viewport_rect(
    config: &GemDexConfig,
    screen: egui::Vec2,
    eased: f32,
    drawer_w: f32,
    drawer_h: f32,
) -> (egui::Pos2, egui::Vec2) {
    let t = eased.clamp(0.0_f32, 1.0_f32);
    match config.edge {
        DockEdge::Right => {
            let win_w = HANDLE_THICKNESS + drawer_w * t;
            let win_h = HANDLE_LENGTH + (drawer_h - HANDLE_LENGTH) * t;
            let x = (screen.x - win_w).max(0.0_f32);
            let max_y = (screen.y - win_h).max(0.0_f32);
            let y = (screen.y * config.offset - win_h * 0.5_f32).clamp(0.0_f32, max_y);
            (egui::pos2(x, y), egui::vec2(win_w, win_h))
        }
        DockEdge::Left => {
            let win_w = HANDLE_THICKNESS + drawer_w * t;
            let win_h = HANDLE_LENGTH + (drawer_h - HANDLE_LENGTH) * t;
            let max_y = (screen.y - win_h).max(0.0_f32);
            let y = (screen.y * config.offset - win_h * 0.5_f32).clamp(0.0_f32, max_y);
            (egui::pos2(0.0_f32, y), egui::vec2(win_w, win_h))
        }
        DockEdge::Top => {
            let win_w = HANDLE_LENGTH + (drawer_w - HANDLE_LENGTH) * t;
            let win_h = HANDLE_THICKNESS + drawer_h * t;
            let max_x = (screen.x - win_w).max(0.0_f32);
            let x = (screen.x * config.offset - win_w * 0.5_f32).clamp(0.0_f32, max_x);
            (egui::pos2(x, 0.0_f32), egui::vec2(win_w, win_h))
        }
        DockEdge::Bottom => {
            let win_w = HANDLE_LENGTH + (drawer_w - HANDLE_LENGTH) * t;
            let win_h = HANDLE_THICKNESS + drawer_h * t;
            let max_x = (screen.x - win_w).max(0.0_f32);
            let x = (screen.x * config.offset - win_w * 0.5_f32).clamp(0.0_f32, max_x);
            let y = (screen.y - win_h).max(0.0_f32);
            (egui::pos2(x, y), egui::vec2(win_w, win_h))
        }
    }
}

/// Native flush edge handle pill with screen-space drag-to-snap.
pub struct EdgeHandle {
    hovered: bool,
    pub dragging: bool,
    drag_grab_offset: Option<egui::Vec2>,
    drag_start_cursor: Option<egui::Pos2>,
    last_drag_pos: Option<egui::Pos2>,
    moved_far: bool,
}

impl EdgeHandle {
    pub fn new() -> Self {
        Self {
            hovered: false,
            dragging: false,
            drag_grab_offset: None,
            drag_start_cursor: None,
            last_drag_pos: None,
            moved_far: false,
        }
    }

    /// Computes the handle's local rect inside the current viewport.
    pub fn local_rect(edge: DockEdge, viewport: egui::Rect) -> egui::Rect {
        match edge {
            DockEdge::Right => {
                // Handle sits on the inner (left) side of the drawer, vertically centered.
                let cy = viewport.center().y;
                egui::Rect::from_min_size(
                    egui::pos2(0.0_f32, (cy - HANDLE_LENGTH * 0.5_f32).max(0.0_f32)),
                    egui::vec2(HANDLE_THICKNESS, HANDLE_LENGTH.min(viewport.height())),
                )
            }
            DockEdge::Left => {
                let cy = viewport.center().y;
                egui::Rect::from_min_size(
                    egui::pos2(
                        (viewport.width() - HANDLE_THICKNESS).max(0.0_f32),
                        (cy - HANDLE_LENGTH * 0.5_f32).max(0.0_f32),
                    ),
                    egui::vec2(HANDLE_THICKNESS, HANDLE_LENGTH.min(viewport.height())),
                )
            }
            DockEdge::Top => {
                let cx = viewport.center().x;
                egui::Rect::from_min_size(
                    egui::pos2(
                        (cx - HANDLE_LENGTH * 0.5_f32).max(0.0_f32),
                        (viewport.height() - HANDLE_THICKNESS).max(0.0_f32),
                    ),
                    egui::vec2(HANDLE_LENGTH.min(viewport.width()), HANDLE_THICKNESS),
                )
            }
            DockEdge::Bottom => {
                let cx = viewport.center().x;
                egui::Rect::from_min_size(
                    egui::pos2((cx - HANDLE_LENGTH * 0.5_f32).max(0.0_f32), 0.0_f32),
                    egui::vec2(HANDLE_LENGTH.min(viewport.width()), HANDLE_THICKNESS),
                )
            }
        }
    }

    /// Renders the handle pill, handles OS-level drag-to-snap via `ViewportCommand::OuterPosition`,
    /// and returns `true` if clicked (without dragging far) to toggle the drawer.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        config: &mut GemDexConfig,
        drawer_open: bool,
        current_outer_pos: egui::Pos2,
    ) -> bool {
        let mut clicked = false;
        let viewport = ctx.screen_rect();
        let rect = Self::local_rect(config.edge, viewport);
        let screen = monitor_size_logical(ctx);
        let ppp = ctx.pixels_per_point();

        let id = egui::Id::new("gemdex_edge_handle");
        let layer_id = egui::LayerId::new(egui::Order::Foreground, id);
        let ui_rect = rect;

        let response = ctx.layer_painter(layer_id);
        let sense_resp = egui::Area::new(id)
            .order(egui::Order::Foreground)
            .fixed_pos(ui_rect.min)
            .show(ctx, |ui| {
                let (alloc_rect, r) =
                    ui.allocate_exact_size(ui_rect.size(), egui::Sense::click_and_drag());
                ui.interact(alloc_rect, id.with("pill"), egui::Sense::click_and_drag())
                    .union(r)
            })
            .inner;

        self.hovered = sense_resp.hovered();

        if sense_resp.drag_started() {
            self.dragging = true;
            self.moved_far = false;
            if let Some(cur) = cursor_screen_pos(ppp) {
                self.drag_start_cursor = Some(cur);
                self.drag_grab_offset = Some(cur - current_outer_pos);
                self.last_drag_pos = Some(current_outer_pos);
            }
        }

        if self.dragging && sense_resp.dragged() {
            if let (Some(cur), Some(grab), Some(start)) = (
                cursor_screen_pos(ppp),
                self.drag_grab_offset,
                self.drag_start_cursor,
            ) {
                if (cur - start).length() > 4.0_f32 {
                    self.moved_far = true;
                }
                let next_pos = egui::pos2(
                    (cur.x - grab.x).clamp(0.0_f32, (screen.x - viewport.width()).max(0.0_f32)),
                    (cur.y - grab.y).clamp(0.0_f32, (screen.y - viewport.height()).max(0.0_f32)),
                );
                self.last_drag_pos = Some(next_pos);
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(next_pos));
            } else {
                let next_pos = current_outer_pos + sense_resp.drag_delta();
                self.moved_far = true;
                self.last_drag_pos = Some(next_pos);
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(next_pos));
            }
        }

        if self.dragging && sense_resp.drag_stopped() {
            self.dragging = false;
            if self.moved_far {
                let final_pos = self.last_drag_pos.unwrap_or(current_outer_pos);
                let center = final_pos + viewport.size() * 0.5_f32;
                let (edge, offset) = snap_to_nearest_edge(center, screen);
                config.edge = edge;
                config.offset = offset;
                let _ = config.save();
            } else {
                clicked = true;
            }
            self.drag_grab_offset = None;
            self.drag_start_cursor = None;
            self.last_drag_pos = None;
        } else if sense_resp.clicked() && !self.moved_far {
            clicked = true;
        }

        let alpha = if self.hovered || self.dragging || drawer_open {
            245
        } else {
            77 // ~30% idle opacity
        };
        let bg = egui::Color32::from_rgba_unmultiplied(20, 20, 20, if drawer_open { 205 } else { alpha });
        let accent = egui::Color32::from_rgba_unmultiplied(255, 31, 31, alpha);
        let arrow_col = egui::Color32::from_rgba_unmultiplied(255, 61, 61, alpha);

        // Rounding flush against screen edge.
        let r = 4.0_f32;
        let rounding = match config.edge {
            DockEdge::Right => egui::Rounding {
                nw: r,
                ne: 0.0_f32,
                sw: r,
                se: 0.0_f32,
            },
            DockEdge::Left => egui::Rounding {
                nw: 0.0_f32,
                ne: r,
                sw: 0.0_f32,
                se: r,
            },
            DockEdge::Top => egui::Rounding {
                nw: 0.0_f32,
                ne: 0.0_f32,
                sw: r,
                se: r,
            },
            DockEdge::Bottom => egui::Rounding {
                nw: r,
                ne: r,
                sw: 0.0_f32,
                se: 0.0_f32,
            },
        };

        response.rect_filled(rect, rounding, bg);
        response.rect_stroke(rect, rounding, egui::Stroke::new(1.0_f32, accent));

        // Draw crisp vector chevron arrow centered in the pill.
        let c = rect.center();
        let d = 4.0_f32;
        let arrow_stroke = egui::Stroke::new(1.6_f32, arrow_col);
        let pts = match (config.edge, drawer_open) {
            (DockEdge::Right, false) | (DockEdge::Left, true) => {
                // Points left: ‹
                [
                    egui::pos2(c.x + d * 0.5_f32, c.y - d),
                    egui::pos2(c.x - d * 0.6_f32, c.y),
                    egui::pos2(c.x + d * 0.5_f32, c.y + d),
                ]
            }
            (DockEdge::Right, true) | (DockEdge::Left, false) => {
                // Points right: ›
                [
                    egui::pos2(c.x - d * 0.5_f32, c.y - d),
                    egui::pos2(c.x + d * 0.6_f32, c.y),
                    egui::pos2(c.x - d * 0.5_f32, c.y + d),
                ]
            }
            (DockEdge::Top, false) | (DockEdge::Bottom, true) => {
                // Points down: ⌄
                [
                    egui::pos2(c.x - d, c.y - d * 0.5_f32),
                    egui::pos2(c.x, c.y + d * 0.6_f32),
                    egui::pos2(c.x + d, c.y - d * 0.5_f32),
                ]
            }
            (DockEdge::Top, true) | (DockEdge::Bottom, false) => {
                // Points up: ⌃
                [
                    egui::pos2(c.x - d, c.y + d * 0.5_f32),
                    egui::pos2(c.x, c.y - d * 0.6_f32),
                    egui::pos2(c.x + d, c.y + d * 0.5_f32),
                ]
            }
        };
        response.line_segment([pts[0], pts[1]], arrow_stroke);
        response.line_segment([pts[1], pts[2]], arrow_stroke);

        clicked
    }
}
