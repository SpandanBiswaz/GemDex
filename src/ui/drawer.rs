use crate::config::{DockEdge, GemDexConfig};
use crate::tools::clipboard::ClipboardState;
use crate::tools::extras::{self, FocusTimer, RgbColor};
use crate::tools::text_utils;
use crate::tools::time_converter;
use crate::tools::translator::{self, TranslatorState};
use crate::tools::unit_converter::{self, UnitCategory};
use crate::tools::{calculator, scratchpad};
use crate::ui::handle::HANDLE_THICKNESS;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Rounding, Stroke, Vec2};
use std::time::{Duration, Instant};

pub const DRAWER_WIDTH: f32 = 356.0_f32;
pub const DRAWER_HEIGHT: f32 = 440.0_f32;

// Translucent surfaces so real Windows Acrylic blur clearly bleeds through.
// Premultiplied equivalents of from_rgba_unmultiplied for const usage.
const BG_DRAWER: Color32 = Color32::from_rgba_premultiplied(15, 15, 15, 185);
const BG_CARD: Color32 = Color32::from_rgba_premultiplied(18, 18, 18, 175);
const BG_RAIL: Color32 = Color32::from_rgba_premultiplied(10, 10, 10, 165);
const BORDER_CRISP: Color32 = Color32::from_rgba_premultiplied(22, 22, 22, 22);
const ACCENT: Color32 = Color32::from_rgb(255, 31, 31);
const ACCENT_LIGHT: Color32 = Color32::from_rgb(255, 61, 61);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(243, 244, 246);
const TEXT_MUTED: Color32 = Color32::from_rgb(156, 163, 175);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolTab {
    Translate,
    Calc,
    Time,
    Units,
    Scratchpad,
    Clipboard,
    TextUtils,
    Extras,
}

impl ToolTab {
    const ALL: &'static [ToolTab] = &[
        ToolTab::Translate,
        ToolTab::Calc,
        ToolTab::Time,
        ToolTab::Units,
        ToolTab::Scratchpad,
        ToolTab::Clipboard,
        ToolTab::TextUtils,
        ToolTab::Extras,
    ];

    fn tooltip(self) -> &'static str {
        match self {
            Self::Translate => "Translator (100+ languages)",
            Self::Calc => "Offline Calculator (meval)",
            Self::Time => "Time Converter (chrono-tz)",
            Self::Units => "Unit Converter (Data / CSS / Temp / Len / Wt)",
            Self::Scratchpad => "Scratchpad (auto-saved note)",
            Self::Clipboard => "Clipboard Pins & History",
            Self::TextUtils => "Text Utils (case, JSON, Base64, URL)",
            Self::Extras => "Color Picker & Focus Timer",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Translate => "Translator",
            Self::Calc => "Calculator",
            Self::Time => "Time Converter",
            Self::Units => "Unit Converter",
            Self::Scratchpad => "Scratchpad",
            Self::Clipboard => "Clipboard Pins",
            Self::TextUtils => "Text Utils",
            Self::Extras => "Picker & Timer",
        }
    }
}

/// Draws crisp 16×16 2D geometric vector icons (`1.5_f32` stroke) with `egui::Painter`.
fn draw_tab_icon(painter: &egui::Painter, rect: Rect, tab: ToolTab, color: Color32) {
    let c = rect.center();
    let s = Stroke::new(1.5_f32, color);
    let thin = Stroke::new(1.2_f32, color);

    match tab {
        ToolTab::Translate => {
            // Globe circle + equator + vertical meridian curves
            let r = 7.0_f32;
            painter.circle_stroke(c, r, s);
            painter.line_segment([Pos2::new(c.x - r, c.y), Pos2::new(c.x + r, c.y)], thin);
            painter.line_segment([Pos2::new(c.x, c.y - r), Pos2::new(c.x, c.y + r)], thin);
            let pts_l = [
                Pos2::new(c.x, c.y - r),
                Pos2::new(c.x - 3.6_f32, c.y - 3.0_f32),
                Pos2::new(c.x - 3.6_f32, c.y + 3.0_f32),
                Pos2::new(c.x, c.y + r),
            ];
            let pts_r = [
                Pos2::new(c.x, c.y - r),
                Pos2::new(c.x + 3.6_f32, c.y - 3.0_f32),
                Pos2::new(c.x + 3.6_f32, c.y + 3.0_f32),
                Pos2::new(c.x, c.y + r),
            ];
            painter.add(egui::Shape::line(pts_l.to_vec(), thin));
            painter.add(egui::Shape::line(pts_r.to_vec(), thin));
        }
        ToolTab::Calc => {
            // Rounded square with + − × = quadrants
            let box_r = Rect::from_center_size(c, Vec2::splat(14.0_f32));
            painter.rect_stroke(box_r, Rounding::same(2.5_f32), s);
            // Cross divider
            painter.line_segment([Pos2::new(c.x, box_r.top()), Pos2::new(c.x, box_r.bottom())], thin);
            painter.line_segment([Pos2::new(box_r.left(), c.y), Pos2::new(box_r.right(), c.y)], thin);
            // Top-left: +
            let q1 = Pos2::new(c.x - 3.5_f32, c.y - 3.5_f32);
            painter.line_segment([Pos2::new(q1.x - 1.8_f32, q1.y), Pos2::new(q1.x + 1.8_f32, q1.y)], thin);
            painter.line_segment([Pos2::new(q1.x, q1.y - 1.8_f32), Pos2::new(q1.x, q1.y + 1.8_f32)], thin);
            // Top-right: −
            let q2 = Pos2::new(c.x + 3.5_f32, c.y - 3.5_f32);
            painter.line_segment([Pos2::new(q2.x - 1.8_f32, q2.y), Pos2::new(q2.x + 1.8_f32, q2.y)], thin);
            // Bottom-left: ×
            let q3 = Pos2::new(c.x - 3.5_f32, c.y + 3.5_f32);
            painter.line_segment(
                [Pos2::new(q3.x - 1.5_f32, q3.y - 1.5_f32), Pos2::new(q3.x + 1.5_f32, q3.y + 1.5_f32)],
                thin,
            );
            painter.line_segment(
                [Pos2::new(q3.x + 1.5_f32, q3.y - 1.5_f32), Pos2::new(q3.x - 1.5_f32, q3.y + 1.5_f32)],
                thin,
            );
            // Bottom-right: =
            let q4 = Pos2::new(c.x + 3.5_f32, c.y + 3.5_f32);
            painter.line_segment(
                [Pos2::new(q4.x - 1.8_f32, q4.y - 1.0_f32), Pos2::new(q4.x + 1.8_f32, q4.y - 1.0_f32)],
                thin,
            );
            painter.line_segment(
                [Pos2::new(q4.x - 1.8_f32, q4.y + 1.0_f32), Pos2::new(q4.x + 1.8_f32, q4.y + 1.0_f32)],
                thin,
            );
        }
        ToolTab::Time => {
            // Clock circle with hour and minute hands
            painter.circle_stroke(c, 7.0_f32, s);
            painter.line_segment([c, Pos2::new(c.x, c.y - 4.5_f32)], s);
            painter.line_segment([c, Pos2::new(c.x + 3.5_f32, c.y + 1.6_f32)], s);
            painter.circle_filled(c, 1.0_f32, color);
        }
        ToolTab::Units => {
            // Opposite horizontal arrows ⇄
            let y1 = c.y - 3.0_f32;
            painter.line_segment([Pos2::new(c.x - 6.0_f32, y1), Pos2::new(c.x + 6.0_f32, y1)], s);
            painter.line_segment([Pos2::new(c.x + 3.0_f32, y1 - 2.8_f32), Pos2::new(c.x + 6.0_f32, y1)], s);
            painter.line_segment([Pos2::new(c.x + 3.0_f32, y1 + 2.8_f32), Pos2::new(c.x + 6.0_f32, y1)], s);

            let y2 = c.y + 3.0_f32;
            painter.line_segment([Pos2::new(c.x - 6.0_f32, y2), Pos2::new(c.x + 6.0_f32, y2)], s);
            painter.line_segment([Pos2::new(c.x - 3.0_f32, y2 - 2.8_f32), Pos2::new(c.x - 6.0_f32, y2)], s);
            painter.line_segment([Pos2::new(c.x - 3.0_f32, y2 + 2.8_f32), Pos2::new(c.x - 6.0_f32, y2)], s);
        }
        ToolTab::Scratchpad => {
            // Note page with 3 lines
            let page = Rect::from_center_size(c, Vec2::new(12.0_f32, 14.0_f32));
            painter.rect_stroke(page, Rounding::same(2.0_f32), s);
            for dy in [-3.0_f32, 0.0_f32, 3.0_f32] {
                painter.line_segment(
                    [
                        Pos2::new(page.left() + 2.6_f32, c.y + dy),
                        Pos2::new(page.right() - 2.6_f32, c.y + dy),
                    ],
                    thin,
                );
            }
        }
        ToolTab::Clipboard => {
            // Clipboard outline + top clip
            let board = Rect::from_center_size(Pos2::new(c.x, c.y + 1.0_f32), Vec2::new(12.0_f32, 13.0_f32));
            painter.rect_stroke(board, Rounding::same(2.0_f32), s);
            let clip = Rect::from_center_size(Pos2::new(c.x, board.top()), Vec2::new(6.0_f32, 3.4_f32));
            painter.rect_filled(clip, Rounding::same(1.0_f32), Color32::from_rgb(20, 20, 20));
            painter.rect_stroke(clip, Rounding::same(1.0_f32), s);
            painter.line_segment(
                [Pos2::new(c.x - 3.0_f32, c.y + 1.0_f32), Pos2::new(c.x + 3.0_f32, c.y + 1.0_f32)],
                thin,
            );
            painter.line_segment(
                [Pos2::new(c.x - 3.0_f32, c.y + 4.0_f32), Pos2::new(c.x + 1.5_f32, c.y + 4.0_f32)],
                thin,
            );
        }
        ToolTab::TextUtils => {
            // Crisp uppercase T + subtle text lines
            let top_y = c.y - 5.5_f32;
            painter.line_segment([Pos2::new(c.x - 5.5_f32, top_y), Pos2::new(c.x + 1.5_f32, top_y)], s);
            painter.line_segment([Pos2::new(c.x - 2.0_f32, top_y), Pos2::new(c.x - 2.0_f32, c.y + 5.5_f32)], s);
            painter.line_segment([Pos2::new(c.x - 4.0_f32, c.y + 5.5_f32), Pos2::new(c.x, c.y + 5.5_f32)], thin);
            // Subtle right lines
            painter.line_segment([Pos2::new(c.x + 2.5_f32, c.y - 1.5_f32), Pos2::new(c.x + 6.5_f32, c.y - 1.5_f32)], thin);
            painter.line_segment([Pos2::new(c.x + 2.5_f32, c.y + 1.8_f32), Pos2::new(c.x + 6.5_f32, c.y + 1.8_f32)], thin);
            painter.line_segment([Pos2::new(c.x + 2.5_f32, c.y + 5.0_f32), Pos2::new(c.x + 5.0_f32, c.y + 5.0_f32)], thin);
        }
        ToolTab::Extras => {
            // Eyedropper silhouette
            let tip = Pos2::new(c.x - 5.5_f32, c.y + 5.5_f32);
            let neck = Pos2::new(c.x + 1.5_f32, c.y - 1.5_f32);
            let bulb = Pos2::new(c.x + 4.8_f32, c.y - 4.8_f32);
            // Tube
            painter.line_segment([Pos2::new(tip.x, tip.y - 2.0_f32), Pos2::new(neck.x - 1.4_f32, neck.y - 1.4_f32)], thin);
            painter.line_segment([Pos2::new(tip.x + 2.0_f32, tip.y), Pos2::new(neck.x + 1.4_f32, neck.y + 1.4_f32)], thin);
            painter.line_segment([tip, Pos2::new(tip.x, tip.y - 2.0_f32)], thin);
            painter.line_segment([tip, Pos2::new(tip.x + 2.0_f32, tip.y)], thin);
            // Collar
            painter.line_segment(
                [Pos2::new(neck.x - 3.2_f32, neck.y - 3.2_f32), Pos2::new(neck.x + 3.2_f32, neck.y + 3.2_f32)],
                s,
            );
            // Bulb
            painter.circle_stroke(bulb, 2.8_f32, s);
        }
    }
}

/// Real Acrylic-blur slide-out drawer with ease-out cubic animation (~180ms),
/// crisp vector tab rail, and 100+ searchable translator languages.
pub struct DrawerPanel {
    pub open: bool,
    pub progress: f32,
    active_tab: ToolTab,
    copied_toast: Option<(String, Instant)>,

    translator: TranslatorState,
    calc_input: String,
    calc_output: String,
    calc_error: Option<String>,
    time_input: String,
    unit_category: UnitCategory,
    unit_from: String,
    unit_input: String,
    scratchpad_text: String,
    scratchpad_dirty: Option<Instant>,
    clipboard: ClipboardState,
    text_input: String,
    text_error: Option<String>,
    picked_color: Option<RgbColor>,
    pub sampling_color: bool,
    timer: FocusTimer,
}

impl DrawerPanel {
    pub fn new() -> Self {
        Self {
            open: false,
            progress: 0.0_f32,
            active_tab: ToolTab::Translate,
            copied_toast: None,
            translator: TranslatorState::new(),
            calc_input: "(128 * 4) + 32".to_string(),
            calc_output: "544".to_string(),
            calc_error: None,
            time_input: String::new(),
            unit_category: UnitCategory::Css,
            unit_from: "px".to_string(),
            unit_input: "16".to_string(),
            scratchpad_text: scratchpad::load(),
            scratchpad_dirty: None,
            clipboard: ClipboardState::load(),
            text_input: String::new(),
            text_error: None,
            picked_color: None,
            sampling_color: false,
            timer: FocusTimer::new(),
        }
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// Ease-out cubic curve: `1 - (1 - t)^3`.
    pub fn ease_out_cubic(t: f32) -> f32 {
        let inv = 1.0_f32 - t.clamp(0.0_f32, 1.0_f32);
        1.0_f32 - inv * inv * inv
    }

    pub fn eased_progress(&self) -> f32 {
        Self::ease_out_cubic(self.progress)
    }

    /// Advances background timers, translator thread, scratchpad autosave, eyedropper, and animation.
    pub fn tick(&mut self, ctx: &egui::Context) {
        if self.timer.tick() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        if self.translator.poll() {
            ctx.request_repaint_after(Duration::from_millis(40));
        }

        if let Some(since) = self.scratchpad_dirty {
            if since.elapsed() >= Duration::from_millis(500) {
                let _ = scratchpad::save(&self.scratchpad_text);
                self.scratchpad_dirty = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
        }

        if self.sampling_color {
            if let Some(c) = extras::pick_color_at_cursor() {
                self.picked_color = Some(c);
            }
            let pressed =
                ctx.input(|i| i.pointer.primary_clicked() || i.key_pressed(egui::Key::Enter));
            let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
            if pressed {
                self.sampling_color = false;
                if let Some(c) = self.picked_color {
                    let hex = c.hex();
                    self.copy_with_history(ctx, &hex, &hex);
                }
            } else if esc {
                self.sampling_color = false;
            } else {
                ctx.request_repaint_after(Duration::from_millis(33));
            }
        }

        let dt = ctx.input(|i| i.unstable_dt).min(0.05_f32);
        let speed = dt / 0.180_f32; // ~180 ms slide animation
        let prev = self.progress;
        if self.open {
            self.progress = (self.progress + speed).min(1.0_f32);
        } else {
            self.progress = (self.progress - speed).max(0.0_f32);
        }
        if (self.progress - prev).abs() > f32::EPSILON && self.progress > 0.0_f32 && self.progress < 1.0_f32 {
            ctx.request_repaint();
        }

        if let Some((_, ts)) = &self.copied_toast {
            if ts.elapsed() > Duration::from_secs(2) {
                self.copied_toast = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }
    }

    fn copy_with_history(&mut self, ctx: &egui::Context, text: &str, label: &str) {
        if text.is_empty() {
            return;
        }
        ctx.copy_text(text.to_string());
        self.clipboard.record(text);
        self.copied_toast = Some((format!("Copied {label}"), Instant::now()));
    }

    fn copy_button(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, text: &str, label: &str) {
        let btn = egui::Button::new(
            RichText::new("Copy")
                .monospace()
                .size(11.0_f32)
                .color(TEXT_PRIMARY),
        )
        .fill(BG_CARD)
        .stroke(Stroke::new(1.0_f32, BORDER_CRISP))
        .rounding(Rounding::same(3.0_f32));
        if ui.add(btn).clicked() {
            self.copy_with_history(ctx, text, label);
        }
    }

    /// Computes the drawer panel rect inside the current viewport, leaving room for the handle pill.
    fn panel_rect(edge: DockEdge, viewport: Rect) -> Option<Rect> {
        let rect = match edge {
            DockEdge::Right => Rect::from_min_max(
                Pos2::new(HANDLE_THICKNESS, 0.0_f32),
                viewport.max,
            ),
            DockEdge::Left => Rect::from_min_max(
                viewport.min,
                Pos2::new((viewport.width() - HANDLE_THICKNESS).max(0.0_f32), viewport.max.y),
            ),
            DockEdge::Top => Rect::from_min_max(
                viewport.min,
                Pos2::new(viewport.max.x, (viewport.height() - HANDLE_THICKNESS).max(0.0_f32)),
            ),
            DockEdge::Bottom => Rect::from_min_max(
                Pos2::new(0.0_f32, HANDLE_THICKNESS),
                viewport.max,
            ),
        };
        if rect.width() > 24.0_f32 && rect.height() > 24.0_f32 {
            Some(rect)
        } else {
            None
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, config: &GemDexConfig) {
        if self.progress <= 0.0_f32 {
            return;
        }
        let Some(rect) = Self::panel_rect(config.edge, ctx.screen_rect()) else {
            return;
        };

        let rounding = match config.edge {
            DockEdge::Right => Rounding {
                nw: 4.0_f32,
                ne: 0.0_f32,
                sw: 4.0_f32,
                se: 0.0_f32,
            },
            DockEdge::Left => Rounding {
                nw: 0.0_f32,
                ne: 4.0_f32,
                sw: 0.0_f32,
                se: 4.0_f32,
            },
            DockEdge::Top => Rounding {
                nw: 0.0_f32,
                ne: 0.0_f32,
                sw: 4.0_f32,
                se: 4.0_f32,
            },
            DockEdge::Bottom => Rounding {
                nw: 4.0_f32,
                ne: 4.0_f32,
                sw: 0.0_f32,
                se: 0.0_f32,
            },
        };

        egui::Area::new(egui::Id::new("gemdex_drawer_area"))
            .order(egui::Order::Middle)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                ui.set_clip_rect(rect);
                egui::Frame::none()
                    .fill(BG_DRAWER)
                    .stroke(Stroke::new(1.0_f32, BORDER_CRISP))
                    .inner_margin(egui::Margin::same(10.0_f32))
                    .rounding(rounding)
                    .show(ui, |ui| {
                        let inner_w = (rect.width() - 20.0_f32).max(1.0_f32);
                        let inner_h = (rect.height() - 20.0_f32).max(1.0_f32);
                        ui.set_min_size(Vec2::new(inner_w, inner_h));
                        ui.set_max_size(Vec2::new(inner_w, inner_h));

                        // Thin razor-red Focus Timer progress bar along the top edge.
                        let progress = self.timer.progress();
                        if self.timer.running || progress > 0.0_f32 {
                            let (bar_rect, _) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 2.5_f32),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(bar_rect, Rounding::ZERO, BORDER_CRISP);
                            let mut fill_rect = bar_rect;
                            fill_rect.set_width(bar_rect.width() * progress);
                            ui.painter().rect_filled(fill_rect, Rounding::ZERO, ACCENT);
                            ui.add_space(4.0_f32);
                        }

                        // Header row: Brand diamond + active tool title + toast/timer
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("◆").color(ACCENT).strong().size(13.0_f32));
                            ui.label(
                                RichText::new(self.active_tab.title())
                                    .color(TEXT_PRIMARY)
                                    .strong()
                                    .size(13.5_f32),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if let Some((msg, _)) = &self.copied_toast {
                                    ui.label(
                                        RichText::new(msg)
                                            .monospace()
                                            .size(10.0_f32)
                                            .color(ACCENT_LIGHT),
                                    );
                                } else if self.timer.running {
                                    ui.label(
                                        RichText::new(self.timer.formatted())
                                            .monospace()
                                            .size(10.5_f32)
                                            .color(ACCENT_LIGHT),
                                    );
                                } else {
                                    ui.label(
                                        RichText::new("GemDex")
                                            .monospace()
                                            .size(10.0_f32)
                                            .color(TEXT_MUTED),
                                    );
                                }
                            });
                        });

                        ui.add_space(6.0_f32);

                        // Crisp 2D vector icon tab rail (no 2-letter text labels)
                        egui::Frame::none()
                            .fill(BG_RAIL)
                            .stroke(Stroke::new(1.0_f32, BORDER_CRISP))
                            .inner_margin(egui::Margin::symmetric(3.0_f32, 3.0_f32))
                            .rounding(Rounding::same(3.0_f32))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(2.0_f32, 0.0_f32);
                                    let btn_size = Vec2::new(
                                        ((ui.available_width() - 14.0_f32) / ToolTab::ALL.len() as f32)
                                            .clamp(30.0_f32, 38.0_f32),
                                        34.0_f32,
                                    );
                                    for &tab in ToolTab::ALL {
                                        let active = self.active_tab == tab;
                                        let (btn_rect, resp) =
                                            ui.allocate_exact_size(btn_size, egui::Sense::click());
                                        let hovered = resp.hovered();
                                        let fill = if active {
                                            Color32::from_rgba_unmultiplied(255, 31, 31, 52)
                                        } else if hovered {
                                            Color32::from_rgba_unmultiplied(255, 255, 255, 16)
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        let stroke = if active {
                                            Stroke::new(1.0_f32, ACCENT)
                                        } else {
                                            Stroke::NONE
                                        };
                                        let icon_col = if active {
                                            ACCENT_LIGHT
                                        } else if hovered {
                                            TEXT_PRIMARY
                                        } else {
                                            TEXT_MUTED
                                        };
                                        ui.painter().rect_filled(btn_rect, Rounding::same(2.0_f32), fill);
                                        if active {
                                            ui.painter().rect_stroke(
                                                btn_rect,
                                                Rounding::same(2.0_f32),
                                                stroke,
                                            );
                                        }
                                        let icon_rect =
                                            Rect::from_center_size(btn_rect.center(), Vec2::splat(16.0_f32));
                                        draw_tab_icon(ui.painter(), icon_rect, tab, icon_col);
                                        if resp.on_hover_text(tab.tooltip()).clicked() {
                                            self.active_tab = tab;
                                        }
                                    }
                                });
                            });

                        ui.add_space(8.0_f32);

                        // Scrollable active tool content
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| match self.active_tab {
                                ToolTab::Translate => self.render_translator(ui, ctx),
                                ToolTab::Calc => self.render_calculator(ui, ctx),
                                ToolTab::Time => self.render_time_converter(ui, ctx),
                                ToolTab::Units => self.render_unit_converter(ui, ctx),
                                ToolTab::Scratchpad => self.render_scratchpad(ui, ctx),
                                ToolTab::Clipboard => self.render_clipboard(ui, ctx),
                                ToolTab::TextUtils => self.render_text_utils(ui, ctx),
                                ToolTab::Extras => self.render_extras(ui, ctx),
                            });
                    });
            });
    }

    fn output_box(ui: &mut egui::Ui, text: &str, is_error: bool) {
        let bg = if is_error {
            Color32::from_rgba_unmultiplied(120, 20, 20, 65)
        } else {
            Color32::from_rgba_unmultiplied(255, 31, 31, 24)
        };
        let stroke_col = if is_error {
            Color32::from_rgba_unmultiplied(255, 61, 61, 110)
        } else {
            Color32::from_rgba_unmultiplied(255, 31, 31, 80)
        };
        egui::Frame::none()
            .fill(bg)
            .stroke(Stroke::new(1.0_f32, stroke_col))
            .inner_margin(egui::Margin::same(8.0_f32))
            .rounding(Rounding::same(3.0_f32))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new(text)
                        .monospace()
                        .size(12.0_f32)
                        .color(if is_error { TEXT_MUTED } else { ACCENT_LIGHT }),
                );
            });
    }

    /// Searchable language selector popup covering 100+ languages.
    fn language_combo(
        ui: &mut egui::Ui,
        id: &str,
        selected: &mut String,
        search: &mut String,
        include_auto: bool,
    ) -> bool {
        let mut changed = false;
        let current_label = translator::language_label(selected);
        egui::ComboBox::from_id_salt(id)
            .width(126.0_f32)
            .height(220.0_f32)
            .selected_text(
                RichText::new(current_label)
                    .size(11.0_f32)
                    .color(TEXT_PRIMARY),
            )
            .show_ui(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(search)
                        .hint_text("Search language or ISO...")
                        .desired_width(170.0_f32),
                );
                ui.separator();
                let q = search.trim().to_lowercase();
                egui::ScrollArea::vertical()
                    .max_height(175.0_f32)
                    .show(ui, |ui| {
                        for (code, label) in translator::LANGUAGES {
                            if !include_auto && *code == "auto" {
                                continue;
                            }
                            if !q.is_empty()
                                && !label.to_lowercase().contains(&q)
                                && !code.to_lowercase().contains(&q)
                            {
                                continue;
                            }
                            let text = format!("{label} ({code})");
                            if ui.selectable_value(selected, (*code).to_string(), text).changed() {
                                changed = true;
                            }
                        }
                    });
            });
        changed
    }

    fn render_translator(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            if Self::language_combo(
                ui,
                "tr_src",
                &mut self.translator.source_lang,
                &mut self.translator.src_search,
                true,
            ) {
                self.translator.mark_dirty();
            }

            if ui
                .add(
                    egui::Button::new(
                        RichText::new("⇄")
                            .monospace()
                            .size(12.0_f32)
                            .color(ACCENT_LIGHT),
                    )
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.0_f32, BORDER_CRISP))
                    .rounding(Rounding::same(2.0_f32)),
                )
                .on_hover_text("Swap languages")
                .clicked()
            {
                self.translator.swap_languages();
            }

            if Self::language_combo(
                ui,
                "tr_dst",
                &mut self.translator.target_lang,
                &mut self.translator.dst_search,
                false,
            ) {
                self.translator.mark_dirty();
            }
        });

        ui.add_space(6.0_f32);
        let resp = ui.add(
            egui::TextEdit::multiline(&mut self.translator.input)
                .hint_text("Type text (auto-translates in 400 ms)...")
                .desired_rows(4)
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Monospace),
        );
        if resp.changed() {
            self.translator.mark_dirty();
        }

        ui.add_space(6.0_f32);
        if let Some(err) = self.translator.error.clone() {
            Self::output_box(ui, &err, true);
        } else {
            let out = if self.translator.output.is_empty() {
                if self.translator.loading {
                    "Translating..."
                } else {
                    "—"
                }
            } else {
                &self.translator.output
            };
            Self::output_box(ui, out, false);
        }

        ui.add_space(6.0_f32);
        ui.horizontal(|ui| {
            let out_copy = self.translator.output.clone();
            self.copy_button(ui, ctx, &out_copy, "translation");
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(if self.translator.loading { "..." } else { "Go" })
                            .monospace()
                            .size(11.0_f32)
                            .color(Color32::WHITE),
                    )
                    .fill(ACCENT)
                    .rounding(Rounding::same(3.0_f32)),
                )
                .clicked()
            {
                self.translator.trigger_now();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{} langs", translator::LANGUAGES.len() - 1))
                        .monospace()
                        .size(9.5_f32)
                        .color(TEXT_MUTED),
                );
            });
        });
    }

    fn render_calculator(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(
            RichText::new("EXPRESSION")
                .monospace()
                .size(10.0_f32)
                .color(TEXT_MUTED),
        );
        let resp = ui.add(
            egui::TextEdit::singleline(&mut self.calc_input)
                .hint_text("e.g. (128 * 4) + sqrt(81)")
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Monospace),
        );
        if resp.changed() {
            match calculator::eval(&self.calc_input) {
                Ok(v) => {
                    self.calc_output = calculator::format_result(v);
                    self.calc_error = None;
                }
                Err(msg) => {
                    self.calc_error = Some(msg);
                }
            }
        }

        ui.add_space(8.0_f32);
        if let Some(err) = self.calc_error.clone() {
            Self::output_box(ui, &err, true);
        } else {
            Self::output_box(ui, &format!("= {}", self.calc_output), false);
        }

        ui.add_space(6.0_f32);
        let copy_val = self.calc_output.clone();
        self.copy_button(ui, ctx, &copy_val, "result");
    }

    fn render_time_converter(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("BASE (HH:MM)")
                    .monospace()
                    .size(10.0_f32)
                    .color(TEXT_MUTED),
            );
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Now")
                            .monospace()
                            .size(10.0_f32)
                            .color(TEXT_PRIMARY),
                    )
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.0_f32, BORDER_CRISP))
                    .rounding(Rounding::same(2.0_f32)),
                )
                .clicked()
            {
                self.time_input.clear();
            }
        });

        ui.add(
            egui::TextEdit::singleline(&mut self.time_input)
                .hint_text("Leave blank for current local time")
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Monospace),
        );

        ui.add_space(6.0_f32);
        match time_converter::parse_base_time(&self.time_input) {
            Ok(base_utc) => {
                let rows = time_converter::convert_all_presets(base_utc);
                if self.time_input.trim().is_empty() {
                    ctx.request_repaint_after(Duration::from_secs(1));
                }
                for (label, formatted) in rows {
                    egui::Frame::none()
                        .fill(BG_CARD)
                        .stroke(Stroke::new(1.0_f32, BORDER_CRISP))
                        .inner_margin(egui::Margin::symmetric(8.0_f32, 5.0_f32))
                        .rounding(Rounding::same(3.0_f32))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{label:<4}"))
                                        .monospace()
                                        .strong()
                                        .size(11.0_f32)
                                        .color(if label == "IST" {
                                            ACCENT_LIGHT
                                        } else {
                                            TEXT_MUTED
                                        }),
                                );
                                ui.label(
                                    RichText::new(&formatted)
                                        .monospace()
                                        .size(11.0_f32)
                                        .color(TEXT_PRIMARY),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("⧉")
                                                    .size(10.5_f32)
                                                    .color(TEXT_MUTED),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text("Copy time")
                                        .clicked()
                                    {
                                        self.copy_with_history(
                                            ctx,
                                            &format!("{label} {formatted}"),
                                            label,
                                        );
                                    }
                                });
                            });
                        });
                    ui.add_space(3.0_f32);
                }
            }
            Err(err) => {
                Self::output_box(ui, &err, true);
            }
        }
    }

    fn render_unit_converter(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0_f32, 4.0_f32);
            for &cat in UnitCategory::ALL {
                let active = self.unit_category == cat;
                let btn = egui::Button::new(
                    RichText::new(cat.label())
                        .monospace()
                        .size(10.5_f32)
                        .color(if active { ACCENT_LIGHT } else { TEXT_MUTED }),
                )
                .fill(if active {
                    Color32::from_rgba_unmultiplied(255, 31, 31, 48)
                } else {
                    BG_CARD
                })
                .stroke(Stroke::new(1.0_f32, if active { ACCENT } else { BORDER_CRISP }))
                .rounding(Rounding::same(2.0_f32));
                if ui.add(btn).clicked() {
                    self.unit_category = cat;
                    self.unit_from = cat.units()[0].to_string();
                }
            }
        });

        ui.add_space(6.0_f32);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.unit_input)
                    .desired_width(ui.available_width() - 74.0_f32)
                    .font(egui::TextStyle::Monospace),
            );
            let units = self.unit_category.units();
            egui::ComboBox::from_id_salt("unit_from_cb")
                .width(64.0_f32)
                .selected_text(&self.unit_from)
                .show_ui(ui, |ui| {
                    for &u in units {
                        ui.selectable_value(&mut self.unit_from, u.to_string(), u);
                    }
                });
        });

        ui.add_space(6.0_f32);
        match self.unit_input.trim().parse::<f64>() {
            Ok(val) => {
                for (u, converted) in
                    unit_converter::convert_all(self.unit_category, val, &self.unit_from)
                {
                    let formatted = format!("{} {u}", unit_converter::format_unit_val(converted));
                    egui::Frame::none()
                        .fill(BG_CARD)
                        .stroke(Stroke::new(1.0_f32, BORDER_CRISP))
                        .inner_margin(egui::Margin::symmetric(8.0_f32, 5.0_f32))
                        .rounding(Rounding::same(3.0_f32))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&formatted)
                                        .monospace()
                                        .size(11.5_f32)
                                        .color(if u == self.unit_from {
                                            ACCENT_LIGHT
                                        } else {
                                            TEXT_PRIMARY
                                        }),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("⧉")
                                                    .size(10.5_f32)
                                                    .color(TEXT_MUTED),
                                            )
                                            .frame(false),
                                        )
                                        .clicked()
                                    {
                                        self.copy_with_history(ctx, &formatted, u);
                                    }
                                });
                            });
                        });
                    ui.add_space(3.0_f32);
                }
            }
            Err(_) => {
                Self::output_box(ui, "Enter a valid number", true);
            }
        }
    }

    fn render_scratchpad(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let resp = ui.add(
            egui::TextEdit::multiline(&mut self.scratchpad_text)
                .hint_text("Quick notes (auto-saves to %APPDATA%/GemDex/scratchpad.txt)")
                .desired_rows(11)
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Monospace),
        );
        if resp.changed() {
            self.scratchpad_dirty = Some(Instant::now());
        }

        ui.add_space(6.0_f32);
        ui.horizontal(|ui| {
            let note = self.scratchpad_text.clone();
            self.copy_button(ui, ctx, &note, "note");
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Clear")
                            .monospace()
                            .size(11.0_f32)
                            .color(TEXT_MUTED),
                    )
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.0_f32, BORDER_CRISP))
                    .rounding(Rounding::same(3.0_f32)),
                )
                .clicked()
            {
                self.scratchpad_text.clear();
                let _ = scratchpad::save("");
                self.scratchpad_dirty = None;
            }
        });
    }

    fn render_clipboard(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.clipboard.draft_pin)
                    .hint_text("Add pinned snippet...")
                    .desired_width(ui.available_width() - 52.0_f32)
                    .font(egui::TextStyle::Monospace),
            );
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Pin")
                            .monospace()
                            .size(11.0_f32)
                            .color(Color32::WHITE),
                    )
                    .fill(ACCENT)
                    .rounding(Rounding::same(3.0_f32)),
                )
                .clicked()
            {
                let text = self.clipboard.draft_pin.clone();
                self.clipboard.pin(&text);
                self.clipboard.draft_pin.clear();
            }
        });

        ui.add_space(6.0_f32);
        ui.label(
            RichText::new("PINNED")
                .monospace()
                .size(10.0_f32)
                .color(ACCENT_LIGHT),
        );
        if self.clipboard.pins.is_empty() {
            ui.label(
                RichText::new("No pinned snippets yet.")
                    .size(11.0_f32)
                    .color(TEXT_MUTED),
            );
        } else {
            let mut to_remove = None;
            for (i, pin) in self.clipboard.pins.clone().iter().enumerate() {
                egui::Frame::none()
                    .fill(Color32::from_rgba_unmultiplied(255, 31, 31, 24))
                    .stroke(Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(255, 31, 31, 75),
                    ))
                    .inner_margin(egui::Margin::symmetric(7.0_f32, 4.0_f32))
                    .rounding(Rounding::same(3.0_f32))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let preview: String = pin.chars().take(28).collect();
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(preview)
                                            .monospace()
                                            .size(11.0_f32)
                                            .color(TEXT_PRIMARY),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Click to copy")
                                .clicked()
                            {
                                self.copy_with_history(ctx, pin, "pin");
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("×").monospace().color(TEXT_MUTED),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text("Unpin")
                                    .clicked()
                                {
                                    to_remove = Some(i);
                                }
                            });
                        });
                    });
                ui.add_space(2.0_f32);
            }
            if let Some(idx) = to_remove {
                self.clipboard.unpin(idx);
            }
        }

        ui.add_space(6.0_f32);
        ui.label(
            RichText::new("RECENT (LAST 10)")
                .monospace()
                .size(10.0_f32)
                .color(TEXT_MUTED),
        );
        if self.clipboard.history.is_empty() {
            ui.label(
                RichText::new("Copy any tool result to populate history.")
                    .size(11.0_f32)
                    .color(TEXT_MUTED),
            );
        } else {
            for item in self.clipboard.history.clone() {
                egui::Frame::none()
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.0_f32, BORDER_CRISP))
                    .inner_margin(egui::Margin::symmetric(7.0_f32, 4.0_f32))
                    .rounding(Rounding::same(3.0_f32))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let preview: String = item.chars().take(26).collect();
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(preview)
                                            .monospace()
                                            .size(11.0_f32)
                                            .color(TEXT_PRIMARY),
                                    )
                                    .frame(false),
                                )
                                .clicked()
                            {
                                self.copy_with_history(ctx, &item, "snippet");
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("Pin")
                                                .monospace()
                                                .size(9.5_f32)
                                                .color(ACCENT_LIGHT),
                                        )
                                        .frame(false),
                                    )
                                    .clicked()
                                {
                                    self.clipboard.pin(&item);
                                }
                            });
                        });
                    });
                ui.add_space(2.0_f32);
            }
        }
    }

    fn render_text_utils(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (words, chars) = text_utils::counts(&self.text_input);
        ui.label(
            RichText::new(format!("{words} words · {chars} chars"))
                .monospace()
                .size(10.0_f32)
                .color(TEXT_MUTED),
        );

        ui.add(
            egui::TextEdit::multiline(&mut self.text_input)
                .hint_text("Paste or type text to transform...")
                .desired_rows(5)
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Monospace),
        );

        ui.add_space(6.0_f32);
        let buttons = [
            "UPPER", "lower", "Title Case", "Trim", "JSON Pretty", "JSON Min", "B64 Enc",
            "B64 Dec", "URL Enc", "URL Dec",
        ];
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0_f32, 4.0_f32);
            for label in buttons {
                let btn = egui::Button::new(
                    RichText::new(label)
                        .monospace()
                        .size(10.0_f32)
                        .color(TEXT_PRIMARY),
                )
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0_f32, BORDER_CRISP))
                .rounding(Rounding::same(2.0_f32));
                if ui.add(btn).clicked() {
                    self.text_error = None;
                    let res: Result<String, String> = match label {
                        "UPPER" => Ok(self.text_input.to_uppercase()),
                        "lower" => Ok(self.text_input.to_lowercase()),
                        "Title Case" => Ok(text_utils::to_title_case(&self.text_input)),
                        "Trim" => Ok(text_utils::trim_strip(&self.text_input)),
                        "JSON Pretty" => text_utils::json_pretty(&self.text_input),
                        "JSON Min" => text_utils::json_minify(&self.text_input),
                        "B64 Enc" => Ok(text_utils::base64_encode(&self.text_input)),
                        "B64 Dec" => text_utils::base64_decode(&self.text_input),
                        "URL Enc" => Ok(text_utils::url_encode(&self.text_input)),
                        "URL Dec" => text_utils::url_decode(&self.text_input),
                        _ => Ok(self.text_input.clone()),
                    };
                    match res {
                        Ok(out) => self.text_input = out,
                        Err(e) => self.text_error = Some(e),
                    }
                }
            }
        });

        if let Some(err) = self.text_error.clone() {
            ui.add_space(6.0_f32);
            Self::output_box(ui, &err, true);
        }

        ui.add_space(6.0_f32);
        let text_copy = self.text_input.clone();
        self.copy_button(ui, ctx, &text_copy, "text");
    }

    fn render_extras(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(
            RichText::new("SCREEN EYEDROPPER")
                .monospace()
                .size(10.0_f32)
                .color(TEXT_MUTED),
        );
        ui.horizontal(|ui| {
            let label = if self.sampling_color {
                "Click or Enter to Lock"
            } else {
                "Pick Pixel Color"
            };
            let btn = egui::Button::new(
                RichText::new(label)
                    .monospace()
                    .size(11.0_f32)
                    .color(Color32::WHITE),
            )
            .fill(if self.sampling_color { ACCENT_LIGHT } else { ACCENT })
            .rounding(Rounding::same(3.0_f32));
            if ui.add(btn).clicked() {
                self.sampling_color = !self.sampling_color;
            }
        });

        if let Some(c) = self.picked_color {
            ui.add_space(6.0_f32);
            egui::Frame::none()
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0_f32, BORDER_CRISP))
                .inner_margin(egui::Margin::same(8.0_f32))
                .rounding(Rounding::same(3.0_f32))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (swatch, _) =
                            ui.allocate_exact_size(Vec2::new(32.0_f32, 32.0_f32), egui::Sense::hover());
                        ui.painter().rect_filled(
                            swatch,
                            Rounding::same(3.0_f32),
                            Color32::from_rgb(c.r, c.g, c.b),
                        );
                        ui.painter().rect_stroke(
                            swatch,
                            Rounding::same(3.0_f32),
                            Stroke::new(1.0_f32, BORDER_CRISP),
                        );
                        ui.vertical(|ui| {
                            let hex = c.hex();
                            let rgb = c.rgb_string();
                            ui.label(
                                RichText::new(&hex)
                                    .monospace()
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.label(
                                RichText::new(&rgb)
                                    .monospace()
                                    .size(10.5_f32)
                                    .color(TEXT_MUTED),
                            );
                        });
                    });
                    ui.add_space(4.0_f32);
                    ui.horizontal(|ui| {
                        let hex = c.hex();
                        let rgb = c.rgb_string();
                        self.copy_button(ui, ctx, &hex, "HEX");
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Copy RGB")
                                        .monospace()
                                        .size(11.0_f32)
                                        .color(TEXT_PRIMARY),
                                )
                                .fill(BG_RAIL)
                                .stroke(Stroke::new(1.0_f32, BORDER_CRISP))
                                .rounding(Rounding::same(3.0_f32)),
                            )
                            .clicked()
                        {
                            self.copy_with_history(ctx, &rgb, "RGB");
                        }
                    });
                });
        }

        ui.add_space(12.0_f32);
        ui.separator();
        ui.add_space(8.0_f32);

        ui.label(
            RichText::new("FOCUS TIMER")
                .monospace()
                .size(10.0_f32)
                .color(TEXT_MUTED),
        );
        ui.label(
            RichText::new(self.timer.formatted())
                .monospace()
                .strong()
                .size(26.0_f32)
                .color(if self.timer.running {
                    ACCENT_LIGHT
                } else {
                    TEXT_PRIMARY
                }),
        );
        ui.add_space(6.0_f32);
        ui.horizontal(|ui| {
            for mins in [5u64, 15, 25] {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("{mins}m"))
                                .monospace()
                                .size(11.0_f32)
                                .color(TEXT_PRIMARY),
                        )
                        .fill(BG_CARD)
                        .stroke(Stroke::new(1.0_f32, BORDER_CRISP))
                        .rounding(Rounding::same(3.0_f32)),
                    )
                    .clicked()
                {
                    self.timer.set_minutes(mins);
                }
            }
            let toggle_label = if self.timer.running { "Pause" } else { "Start" };
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(toggle_label)
                            .monospace()
                            .size(11.0_f32)
                            .color(Color32::WHITE),
                    )
                    .fill(ACCENT)
                    .rounding(Rounding::same(3.0_f32)),
                )
                .clicked()
            {
                self.timer.toggle();
            }
            if ui
                .add(
                    egui::Button::new(
                        RichText::new("Reset")
                            .monospace()
                            .size(11.0_f32)
                            .color(TEXT_MUTED),
                    )
                    .fill(BG_CARD)
                    .stroke(Stroke::new(1.0_f32, BORDER_CRISP))
                    .rounding(Rounding::same(3.0_f32)),
                )
                .clicked()
            {
                self.timer.reset();
            }
        });
    }
}
