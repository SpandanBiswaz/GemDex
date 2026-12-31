use crate::config::{DockEdge, GemDexConfig};
use eframe::egui;

/// Tiny always-on-top edge arrow handle.
///
/// - Starts at Right edge, 40% down (`edge: Right, offset: 0.40`).
/// - Idle opacity: ~30% (`alpha = 77`), brightening to 100% on hover/drag.
/// - Dragging snaps to nearest edge (`Left`, `Right`, `Top`, `Bottom`) and persists to config.
pub struct EdgeHandle {
    hovered: bool,
    dragging: bool,
    drag_pos: Option<egui::Pos2>,
}

impl EdgeHandle {
    pub fn new() -> Self {
        Self {
            hovered: false,
            dragging: false,
            drag_pos: None,
        }
    }

    fn snap_to_nearest_edge(pos: egui::Pos2, screen: egui::Rect) -> (DockEdge, f32) {
        let d_left = (pos.x - screen.left()).abs();
        let d_right = (screen.right() - pos.x).abs();
        let d_top = (pos.y - screen.top()).abs();
        let d_bottom = (screen.bottom() - pos.y).abs();

        let min_d = d_left.min(d_right).min(d_top).min(d_bottom);
        let rel_x = ((pos.x - screen.left()) / screen.width().max(1.0)).clamp(0.08, 0.92);
        let rel_y = ((pos.y - screen.top()) / screen.height().max(1.0)).clamp(0.08, 0.92);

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

    fn anchored_pos(config: &GemDexConfig, screen: egui::Rect, size: egui::Vec2) -> egui::Pos2 {
        match config.edge {
            DockEdge::Right => egui::pos2(
                screen.right() - size.x,
                screen.top() + screen.height() * config.offset - size.y * 0.5,
            ),
            DockEdge::Left => egui::pos2(
                screen.left(),
                screen.top() + screen.height() * config.offset - size.y * 0.5,
            ),
            DockEdge::Top => egui::pos2(
                screen.left() + screen.width() * config.offset - size.x * 0.5,
                screen.top(),
            ),
            DockEdge::Bottom => egui::pos2(
                screen.left() + screen.width() * config.offset - size.x * 0.5,
                screen.bottom() - size.y,
            ),
        }
    }

    /// Renders the handle and returns `true` if clicked to toggle the drawer.
    pub fn show(&mut self, ctx: &egui::Context, config: &mut GemDexConfig) -> bool {
        let mut clicked = false;
        let screen = ctx.screen_rect();
        let horizontal = matches!(config.edge, DockEdge::Top | DockEdge::Bottom);
        let handle_size = if horizontal {
            egui::vec2(54.0, 20.0)
        } else {
            egui::vec2(20.0, 54.0)
        };

        let alpha = if self.hovered || self.dragging { 255 } else { 77 }; // ~30% idle
        let accent = egui::Color32::from_rgba_unmultiplied(255, 31, 31, alpha);

        let glyph = match config.edge {
            DockEdge::Right => "‹",
            DockEdge::Left => "›",
            DockEdge::Top => "⌄",
            DockEdge::Bottom => "⌃",
        };

        let anchor = self
            .drag_pos
            .unwrap_or_else(|| Self::anchored_pos(config, screen, handle_size));

        egui::Area::new(egui::Id::new("gemdex_edge_handle"))
            .order(egui::Order::Foreground)
            .fixed_pos(anchor)
            .show(ctx, |ui| {
                let (rect, response) =
                    ui.allocate_exact_size(handle_size, egui::Sense::click_and_drag());

                self.hovered = response.hovered();
                self.dragging = response.dragged();

                let painter = ui.painter();
                painter.rect_filled(
                    rect,
                    egui::Rounding::same(3.0),
                    egui::Color32::from_rgba_unmultiplied(26, 26, 26, alpha),
                );
                painter.rect_stroke(
                    rect,
                    egui::Rounding::same(3.0),
                    egui::Stroke::new(1.0, accent),
                );
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    glyph,
                    egui::FontId::monospace(18.0),
                    egui::Color32::from_rgba_unmultiplied(255, 61, 61, alpha),
                );

                if response.clicked() {
                    clicked = true;
                }

                if response.dragged() {
                    let next = anchor + response.drag_delta();
                    self.drag_pos = Some(next);
                }

                if response.drag_stopped() {
                    if let Some(final_pos) = self.drag_pos.take() {
                        let center = final_pos + handle_size * 0.5;
                        let (edge, offset) = Self::snap_to_nearest_edge(center, screen);
                        config.edge = edge;
                        config.offset = offset;
                        let _ = config.save();
                    }
                }
            });

        clicked
    }
}
