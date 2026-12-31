use crate::config::{DockEdge, GemDexConfig};
use crate::tools::clipboard::ClipboardState;
use crate::tools::extras::{self, FocusTimer, RgbColor};
use crate::tools::text_utils;
use crate::tools::time_converter;
use crate::tools::translator::{self, TranslatorState};
use crate::tools::unit_converter::{self, UnitCategory};
use crate::tools::{calculator, scratchpad};
use crate::ui::handle::active_strip_thickness;
use chrono::{Datelike, Local, Utc};
use chrono_tz::Tz;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Rounding, Stroke, Vec2};
use std::time::{Duration, Instant};

pub const DRAWER_WIDTH: f32 = 360.0_f32;
pub const DRAWER_HEIGHT: f32 = 440.0_f32;

// Exact blueprint palette tokens
const ACCENT: Color32 = Color32::from_rgb(255, 31, 31); // #FF1F1F
const ACCENT_HOVER: Color32 = Color32::from_rgb(255, 61, 61); // #FF3D3D
const TEXT_PRIMARY: Color32 = Color32::from_rgb(244, 244, 245); // #F4F4F5
const TEXT_SECONDARY: Color32 = Color32::from_rgb(161, 161, 170); // #A1A1AA
const TEXT_MUTED: Color32 = Color32::from_rgb(113, 113, 122); // #71717A
const POPUP_OPAQUE: Color32 = Color32::from_rgb(24, 24, 27); // #18181B

fn glass_base() -> Color32 {
    Color32::from_rgba_unmultiplied(16, 16, 18, 215)
}
fn loading_bg() -> Color32 {
    Color32::from_rgb(22, 22, 26) // #16161A sleek loading frame
}
fn card_bg() -> Color32 {
    Color32::from_rgba_unmultiplied(24, 24, 28, 220) // Deep charcoal card
}
fn card_hover() -> Color32 {
    Color32::from_rgba_unmultiplied(36, 36, 42, 235)
}
fn btn_surface() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 26) // rgba(255,255,255,0.10) readable btn fill
}
fn card_border() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 18) // Crisp subtle 1px border
}
fn divider() -> Color32 {
    Color32::from_rgba_unmultiplied(255, 255, 255, 18)
}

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
            Self::Translate => "Translator",
            Self::Calc => "Calculator",
            Self::Time => "Time",
            Self::Units => "Units",
            Self::Scratchpad => "Scratchpad",
            Self::Clipboard => "Clipboard",
            Self::TextUtils => "Text Utils",
            Self::Extras => "Picker & Timer",
        }
    }

    fn title(self) -> &'static str {
        self.tooltip()
    }
}

fn load_logo_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let bytes = include_bytes!("../../assets/gemdex-logo.png");
    let decoded = image::load_from_memory(bytes).ok()?;
    let resized = decoded
        .resize(64, 64, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let size = [resized.width() as usize, resized.height() as usize];
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, resized.as_raw());
    Some(ctx.load_texture("gemdex_logo", color_image, egui::TextureOptions::LINEAR))
}

/// Crisp vector icons for UI chrome (zero Unicode glyphs that can become tofu boxes).
fn draw_chevron_down(painter: &egui::Painter, center: Pos2, color: Color32) {
    let s = Stroke::new(1.5_f32, color);
    painter.line_segment(
        [Pos2::new(center.x - 3.5_f32, center.y - 1.6_f32), Pos2::new(center.x, center.y + 2.0_f32)],
        s,
    );
    painter.line_segment(
        [Pos2::new(center.x, center.y + 2.0_f32), Pos2::new(center.x + 3.5_f32, center.y - 1.6_f32)],
        s,
    );
}

fn draw_minimize_dash(painter: &egui::Painter, center: Pos2, color: Color32) {
    let s = Stroke::new(1.5_f32, color);
    painter.line_segment(
        [Pos2::new(center.x - 4.5_f32, center.y), Pos2::new(center.x + 4.5_f32, center.y)],
        s,
    );
}

fn draw_close_x(painter: &egui::Painter, center: Pos2, color: Color32, r: f32) {
    let s = Stroke::new(1.5_f32, color);
    painter.line_segment(
        [Pos2::new(center.x - r, center.y - r), Pos2::new(center.x + r, center.y + r)],
        s,
    );
    painter.line_segment(
        [Pos2::new(center.x + r, center.y - r), Pos2::new(center.x - r, center.y + r)],
        s,
    );
}

fn draw_backspace_icon(painter: &egui::Painter, center: Pos2, color: Color32) {
    let s = Stroke::new(1.5_f32, color);
    let pts = [
        Pos2::new(center.x - 6.0_f32, center.y),
        Pos2::new(center.x - 2.5_f32, center.y - 4.0_f32),
        Pos2::new(center.x + 6.0_f32, center.y - 4.0_f32),
        Pos2::new(center.x + 6.0_f32, center.y + 4.0_f32),
        Pos2::new(center.x - 2.5_f32, center.y + 4.0_f32),
        Pos2::new(center.x - 6.0_f32, center.y),
    ];
    painter.add(egui::Shape::line(pts.to_vec(), s));
    draw_close_x(painter, Pos2::new(center.x + 1.8_f32, center.y), color, 2.0_f32);
}

/// Draws crisp 16×16 2D geometric vector icons (`1.5_f32` stroke).
fn draw_tab_icon(painter: &egui::Painter, rect: Rect, tab: ToolTab, color: Color32) {
    let c = rect.center();
    let s = Stroke::new(1.5_f32, color);
    let thin = Stroke::new(1.2_f32, color);

    match tab {
        ToolTab::Translate => {
            let r = 6.8_f32;
            painter.circle_stroke(c, r, s);
            painter.line_segment([Pos2::new(c.x - r, c.y), Pos2::new(c.x + r, c.y)], thin);
            let pts_l = [
                Pos2::new(c.x, c.y - r),
                Pos2::new(c.x - 3.3_f32, c.y - 2.6_f32),
                Pos2::new(c.x - 3.3_f32, c.y + 2.6_f32),
                Pos2::new(c.x, c.y + r),
            ];
            let pts_r = [
                Pos2::new(c.x, c.y - r),
                Pos2::new(c.x + 3.3_f32, c.y - 2.6_f32),
                Pos2::new(c.x + 3.3_f32, c.y + 2.6_f32),
                Pos2::new(c.x, c.y + r),
            ];
            painter.add(egui::Shape::line(pts_l.to_vec(), thin));
            painter.add(egui::Shape::line(pts_r.to_vec(), thin));
        }
        ToolTab::Calc => {
            let box_r = Rect::from_center_size(c, Vec2::splat(13.5_f32));
            painter.rect_stroke(box_r, Rounding::same(2.5_f32), s);
            painter.line_segment([Pos2::new(c.x, box_r.top()), Pos2::new(c.x, box_r.bottom())], thin);
            painter.line_segment([Pos2::new(box_r.left(), c.y), Pos2::new(box_r.right(), c.y)], thin);
            let q1 = Pos2::new(c.x - 3.4_f32, c.y - 3.4_f32);
            painter.line_segment([Pos2::new(q1.x - 1.6_f32, q1.y), Pos2::new(q1.x + 1.6_f32, q1.y)], thin);
            painter.line_segment([Pos2::new(q1.x, q1.y - 1.6_f32), Pos2::new(q1.x, q1.y + 1.6_f32)], thin);
            let q2 = Pos2::new(c.x + 3.4_f32, c.y - 3.4_f32);
            painter.line_segment([Pos2::new(q2.x - 1.6_f32, q2.y), Pos2::new(q2.x + 1.6_f32, q2.y)], thin);
            let q3 = Pos2::new(c.x - 3.4_f32, c.y + 3.4_f32);
            painter.line_segment([Pos2::new(q3.x - 1.4_f32, q3.y - 1.4_f32), Pos2::new(q3.x + 1.4_f32, q3.y + 1.4_f32)], thin);
            painter.line_segment([Pos2::new(q3.x + 1.4_f32, q3.y - 1.4_f32), Pos2::new(q3.x - 1.4_f32, q3.y + 1.4_f32)], thin);
            let q4 = Pos2::new(c.x + 3.4_f32, c.y + 3.4_f32);
            painter.line_segment([Pos2::new(q4.x - 1.6_f32, q4.y - 0.9_f32), Pos2::new(q4.x + 1.6_f32, q4.y - 0.9_f32)], thin);
            painter.line_segment([Pos2::new(q4.x - 1.6_f32, q4.y + 0.9_f32), Pos2::new(q4.x + 1.6_f32, q4.y + 0.9_f32)], thin);
        }
        ToolTab::Time => {
            painter.circle_stroke(c, 6.8_f32, s);
            painter.line_segment([c, Pos2::new(c.x, c.y - 4.2_f32)], s);
            painter.line_segment([c, Pos2::new(c.x + 3.3_f32, c.y + 1.5_f32)], s);
            painter.circle_filled(c, 1.0_f32, color);
        }
        ToolTab::Units => {
            let y1 = c.y - 3.0_f32;
            painter.line_segment([Pos2::new(c.x - 5.8_f32, y1), Pos2::new(c.x + 5.8_f32, y1)], s);
            painter.line_segment([Pos2::new(c.x + 3.0_f32, y1 - 2.6_f32), Pos2::new(c.x + 5.8_f32, y1)], s);
            painter.line_segment([Pos2::new(c.x + 3.0_f32, y1 + 2.6_f32), Pos2::new(c.x + 5.8_f32, y1)], s);
            let y2 = c.y + 3.0_f32;
            painter.line_segment([Pos2::new(c.x - 5.8_f32, y2), Pos2::new(c.x + 5.8_f32, y2)], s);
            painter.line_segment([Pos2::new(c.x - 3.0_f32, y2 - 2.6_f32), Pos2::new(c.x - 5.8_f32, y2)], s);
            painter.line_segment([Pos2::new(c.x - 3.0_f32, y2 + 2.6_f32), Pos2::new(c.x - 5.8_f32, y2)], s);
        }
        ToolTab::Scratchpad => {
            let page = Rect::from_center_size(c, Vec2::new(11.6_f32, 13.6_f32));
            painter.rect_stroke(page, Rounding::same(2.0_f32), s);
            for dy in [-3.0_f32, 0.0_f32, 3.0_f32] {
                painter.line_segment(
                    [
                        Pos2::new(page.left() + 2.5_f32, c.y + dy),
                        Pos2::new(page.right() - 2.5_f32, c.y + dy),
                    ],
                    thin,
                );
            }
        }
        ToolTab::Clipboard => {
            let board = Rect::from_center_size(Pos2::new(c.x, c.y + 1.0_f32), Vec2::new(11.6_f32, 12.6_f32));
            painter.rect_stroke(board, Rounding::same(2.0_f32), s);
            let clip = Rect::from_center_size(Pos2::new(c.x, board.top()), Vec2::new(5.6_f32, 3.2_f32));
            painter.rect_filled(clip, Rounding::same(1.0_f32), Color32::from_rgb(16, 16, 18));
            painter.rect_stroke(clip, Rounding::same(1.0_f32), s);
            painter.line_segment([Pos2::new(c.x - 2.8_f32, c.y + 1.2_f32), Pos2::new(c.x + 2.8_f32, c.y + 1.2_f32)], thin);
            painter.line_segment([Pos2::new(c.x - 2.8_f32, c.y + 4.0_f32), Pos2::new(c.x + 1.4_f32, c.y + 4.0_f32)], thin);
        }
        ToolTab::TextUtils => {
            let top_y = c.y - 5.2_f32;
            painter.line_segment([Pos2::new(c.x - 5.2_f32, top_y), Pos2::new(c.x + 1.4_f32, top_y)], s);
            painter.line_segment([Pos2::new(c.x - 1.9_f32, top_y), Pos2::new(c.x - 1.9_f32, c.y + 5.2_f32)], s);
            painter.line_segment([Pos2::new(c.x - 3.8_f32, c.y + 5.2_f32), Pos2::new(c.x, c.y + 5.2_f32)], thin);
            painter.line_segment([Pos2::new(c.x + 2.5_f32, c.y - 1.4_f32), Pos2::new(c.x + 6.2_f32, c.y - 1.4_f32)], thin);
            painter.line_segment([Pos2::new(c.x + 2.5_f32, c.y + 1.8_f32), Pos2::new(c.x + 6.2_f32, c.y + 1.8_f32)], thin);
            painter.line_segment([Pos2::new(c.x + 2.5_f32, c.y + 5.0_f32), Pos2::new(c.x + 4.8_f32, c.y + 5.0_f32)], thin);
        }
        ToolTab::Extras => {
            let tip = Pos2::new(c.x - 5.2_f32, c.y + 5.2_f32);
            let neck = Pos2::new(c.x + 1.4_f32, c.y - 1.4_f32);
            let bulb = Pos2::new(c.x + 4.5_f32, c.y - 4.5_f32);
            painter.line_segment([Pos2::new(tip.x, tip.y - 2.0_f32), Pos2::new(neck.x - 1.4_f32, neck.y - 1.4_f32)], thin);
            painter.line_segment([Pos2::new(tip.x + 2.0_f32, tip.y), Pos2::new(neck.x + 1.4_f32, neck.y + 1.4_f32)], thin);
            painter.line_segment([tip, Pos2::new(tip.x, tip.y - 2.0_f32)], thin);
            painter.line_segment([tip, Pos2::new(tip.x + 2.0_f32, tip.y)], thin);
            painter.line_segment([Pos2::new(neck.x - 3.0_f32, neck.y - 3.0_f32), Pos2::new(neck.x + 3.0_f32, neck.y + 3.0_f32)], s);
            painter.circle_stroke(bulb, 2.6_f32, s);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PickerSide {
    Source,
    Target,
}

pub struct DrawerPanel {
    pub open: bool,
    pub progress: f32,
    pub request_quit: bool,
    quit_confirm_open: bool,
    active_tab: ToolTab,
    tab_anim: f32,
    dock_indicator_idx: f32,
    logo_tex: Option<egui::TextureHandle>,
    logo_loaded: bool,
    copied_toast: Option<(String, Instant)>,
    translator_copied_at: Option<Instant>,
    lang_picker_open: Option<PickerSide>,
    lang_picker_just_opened: bool,

    translator: TranslatorState,
    calc_input: String,
    calc_expr_line: String,
    calc_just_evaluated: bool,
    calc_output: String,
    calc_error: Option<String>,
    calc_history: Vec<(String, String)>,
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
            request_quit: false,
            quit_confirm_open: false,
            active_tab: ToolTab::Translate,
            tab_anim: 1.0_f32,
            dock_indicator_idx: 0.0_f32,
            logo_tex: None,
            logo_loaded: false,
            copied_toast: None,
            translator_copied_at: None,
            lang_picker_open: None,
            lang_picker_just_opened: false,
            translator: TranslatorState::new(),
            calc_input: "0".to_string(),
            calc_expr_line: String::new(),
            calc_just_evaluated: false,
            calc_output: "0".to_string(),
            calc_error: None,
            calc_history: vec![
                ("(128 * 4) + 32".to_string(), "544".to_string()),
                ("1920 / 16".to_string(), "120".to_string()),
            ],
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

    pub fn is_animating(&self) -> bool {
        (self.open && self.progress < 1.0_f32) || (!self.open && self.progress > 0.0_f32)
    }

    pub fn has_modal_open(&self) -> bool {
        self.lang_picker_open.is_some() || self.quit_confirm_open
    }

    pub fn ease_out_cubic(t: f32) -> f32 {
        let inv = 1.0_f32 - t.clamp(0.0_f32, 1.0_f32);
        1.0_f32 - inv * inv * inv
    }

    pub fn eased_progress(&self) -> f32 {
        Self::ease_out_cubic(self.progress)
    }

    pub fn tick(&mut self, ctx: &egui::Context) -> bool {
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
            let lock = ctx.input(|i| i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::Enter));
            let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
            if lock {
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
        let speed = dt / 0.180_f32; // Smooth 180 ms ease-out cubic open/close
        let was_animating = self.is_animating();
        if self.open {
            self.progress = (self.progress + speed).min(1.0_f32);
        } else {
            self.progress = (self.progress - speed).max(0.0_f32);
        }
        let still_animating = self.is_animating();
        if still_animating {
            ctx.request_repaint();
        }

        // Smooth 120 ms tab cross-fade
        if self.tab_anim < 1.0_f32 {
            self.tab_anim = (self.tab_anim + dt / 0.120_f32).min(1.0_f32);
            ctx.request_repaint();
        }

        // Smoothly animate razor-red dock underline indicator
        let target_idx = ToolTab::ALL
            .iter()
            .position(|&t| t == self.active_tab)
            .unwrap_or(0) as f32;
        if (self.dock_indicator_idx - target_idx).abs() > 0.005_f32 {
            self.dock_indicator_idx += (target_idx - self.dock_indicator_idx) * (dt * 18.0_f32).min(1.0_f32);
            ctx.request_repaint();
        } else {
            self.dock_indicator_idx = target_idx;
        }

        if let Some((_, ts)) = &self.copied_toast {
            if ts.elapsed() > Duration::from_secs(2) {
                self.copied_toast = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }
        if let Some(ts) = self.translator_copied_at {
            if ts.elapsed() > Duration::from_millis(1500) {
                self.translator_copied_at = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(150));
            }
        }

        was_animating && !still_animating
    }

    fn copy_with_history(&mut self, ctx: &egui::Context, text: &str, label: &str) {
        if text.is_empty() {
            return;
        }
        ctx.copy_text(text.to_string());
        self.clipboard.record(text);
        self.copied_toast = Some((format!("Copied {label}"), Instant::now()));
    }

    fn subtle_copy_btn(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, text: &str, label: &str) {
        let btn = egui::Button::new(RichText::new("Copy").size(11.0_f32).color(TEXT_PRIMARY))
            .fill(btn_surface())
            .stroke(Stroke::new(1.0_f32, card_border()))
            .min_size(Vec2::new(48.0_f32, 26.0_f32))
            .rounding(Rounding::same(4.0_f32));
        if ui.add(btn).clicked() {
            self.copy_with_history(ctx, text, label);
        }
    }

    fn primary_btn(ui: &mut egui::Ui, label: &str) -> egui::Response {
        let btn = egui::Button::new(
            RichText::new(label)
                .size(11.5_f32)
                .strong()
                .color(Color32::WHITE),
        )
        .fill(ACCENT)
        .stroke(Stroke::NONE)
        .min_size(Vec2::new(44.0_f32, 26.0_f32))
        .rounding(Rounding::same(4.0_f32));
        ui.add(btn)
    }

    fn draw_divider(ui: &mut egui::Ui) {
        let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0_f32), egui::Sense::hover());
        ui.painter().rect_filled(r, Rounding::ZERO, divider());
    }

    fn panel_rect(edge: DockEdge, viewport: Rect, eased: f32) -> Option<Rect> {
        let strip = active_strip_thickness(eased);
        let rect = match edge {
            DockEdge::Right => Rect::from_min_max(Pos2::new(strip, 0.0_f32), viewport.max),
            DockEdge::Left => Rect::from_min_max(
                viewport.min,
                Pos2::new((viewport.width() - strip).max(0.0_f32), viewport.max.y),
            ),
            DockEdge::Top => Rect::from_min_max(
                viewport.min,
                Pos2::new(viewport.max.x, (viewport.height() - strip).max(0.0_f32)),
            ),
            DockEdge::Bottom => Rect::from_min_max(Pos2::new(0.0_f32, strip), viewport.max),
        };
        if rect.width() > 48.0_f32 && rect.height() > 64.0_f32 {
            Some(rect)
        } else {
            None
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, config: &GemDexConfig, eased: f32) {
        // Render full drawer immediately on frame 1 when open so DWM never paints a blank rectangle.
        if !self.open && self.progress <= 0.0_f32 {
            return;
        }
        let Some(rect) = Self::panel_rect(config.edge, ctx.screen_rect(), eased) else {
            return;
        };

        if !self.logo_loaded {
            self.logo_loaded = true;
            self.logo_tex = load_logo_texture(ctx);
        }

        egui::Area::new(egui::Id::new("gemdex_drawer_area"))
            .order(egui::Order::Middle)
            .fixed_pos(rect.min)
            .show(ctx, |ui| {
                ui.set_clip_rect(rect);

                // Sleek #16161A loading frame during early open/resize so DWM never flashes a blank brown box.
                if self.open && self.progress < 0.15_f32 {
                    ui.painter().rect_filled(rect, Rounding::ZERO, loading_bg());
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect), |ui| {
                        ui.centered_and_justified(|ui| {
                            ui.vertical_centered(|ui| {
                                if let Some(tex) = &self.logo_tex {
                                    ui.add(
                                        egui::Image::new(tex)
                                            .fit_to_exact_size(Vec2::splat(24.0_f32)),
                                    );
                                    ui.add_space(6.0_f32);
                                }
                                ui.spinner();
                            });
                        });
                    });
                    ctx.request_repaint();
                    return;
                }

                // Paint matte charcoal base immediately before widgets
                ui.painter().rect_filled(rect, Rounding::ZERO, glass_base());
                ui.set_opacity(eased.clamp(0.15_f32, 1.0_f32));

                // Optional 2px razor-red timer bar along the very top edge
                let timer_progress = self.timer.progress();
                let top_bar_h = if self.timer.running || timer_progress > 0.0_f32 {
                    let bar_bg = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 2.0_f32));
                    ui.painter().rect_filled(bar_bg, Rounding::ZERO, divider());
                    let bar_fg = Rect::from_min_size(
                        rect.min,
                        Vec2::new(rect.width() * timer_progress, 2.0_f32),
                    );
                    ui.painter().rect_filled(bar_fg, Rounding::ZERO, ACCENT);
                    2.0_f32
                } else {
                    0.0_f32
                };

                // 1. Header (42px)
                let header_rect = Rect::from_min_size(
                    Pos2::new(rect.left(), rect.top() + top_bar_h),
                    Vec2::new(rect.width(), 42.0_f32),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(header_rect.shrink2(Vec2::new(14.0_f32, 0.0_f32))), |ui| {
                    ui.centered_and_justified(|ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0_f32;
                            if let Some(tex) = &self.logo_tex {
                                ui.add(
                                    egui::Image::new(tex)
                                        .fit_to_exact_size(Vec2::splat(18.0_f32)),
                                );
                            }
                            ui.label(
                                RichText::new(self.active_tab.title())
                                    .size(13.5_f32)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.spacing_mut().item_spacing.x = 4.0_f32;
                                // × Quit button (opens in-panel confirmation)
                                let (x_rect, x_resp) = ui.allocate_exact_size(
                                    Vec2::new(24.0_f32, 24.0_f32),
                                    egui::Sense::click(),
                                );
                                if x_resp.hovered() {
                                    ui.painter().rect_filled(
                                        x_rect,
                                        Rounding::same(4.0_f32),
                                        Color32::from_rgba_unmultiplied(255, 31, 31, 45),
                                    );
                                }
                                draw_close_x(
                                    ui.painter(),
                                    x_rect.center(),
                                    if x_resp.hovered() { ACCENT_HOVER } else { TEXT_SECONDARY },
                                    4.0_f32,
                                );
                                if x_resp.on_hover_text("Quit GemDex").clicked() {
                                    self.quit_confirm_open = !self.quit_confirm_open;
                                }

                                // − Minimize to edge button
                                let (m_rect, m_resp) = ui.allocate_exact_size(
                                    Vec2::new(24.0_f32, 24.0_f32),
                                    egui::Sense::click(),
                                );
                                if m_resp.hovered() {
                                    ui.painter().rect_filled(
                                        m_rect,
                                        Rounding::same(4.0_f32),
                                        card_hover(),
                                    );
                                }
                                draw_minimize_dash(
                                    ui.painter(),
                                    m_rect.center(),
                                    if m_resp.hovered() { TEXT_PRIMARY } else { TEXT_SECONDARY },
                                );
                                if m_resp.on_hover_text("Minimize to edge").clicked() {
                                    self.quit_confirm_open = false;
                                    self.open = false;
                                }

                                if let Some((msg, _)) = &self.copied_toast {
                                    ui.label(
                                        RichText::new(msg).size(10.5_f32).color(ACCENT_HOVER),
                                    );
                                } else if self.timer.running {
                                    ui.label(
                                        RichText::new(self.timer.formatted())
                                            .monospace()
                                            .size(11.0_f32)
                                            .color(ACCENT_HOVER),
                                    );
                                }
                            });
                        });
                    });
                });

                // Header bottom 1px divider
                ui.painter().rect_filled(
                    Rect::from_min_size(
                        Pos2::new(rect.left(), header_rect.bottom()),
                        Vec2::new(rect.width(), 1.0_f32),
                    ),
                    Rounding::ZERO,
                    divider(),
                );

                // 3. Bottom Icon Dock (44px)
                let dock_h = 44.0_f32;
                let dock_rect = Rect::from_min_max(
                    Pos2::new(rect.left(), rect.bottom() - dock_h),
                    rect.max,
                );
                ui.painter().rect_filled(
                    Rect::from_min_size(dock_rect.min, Vec2::new(rect.width(), 1.0_f32)),
                    Rounding::ZERO,
                    divider(),
                );

                let dock_inner = dock_rect.shrink2(Vec2::new(10.0_f32, 0.0_f32));
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(dock_inner), |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0_f32;
                        let slot_w = (ui.available_width() / ToolTab::ALL.len() as f32).max(32.0_f32);
                        let row_top = ui.cursor().top();
                        for &tab in ToolTab::ALL {
                            let active = self.active_tab == tab;
                            let (btn_rect, resp) = ui.allocate_exact_size(
                                Vec2::new(slot_w, 34.0_f32),
                                egui::Sense::click(),
                            );
                            let hovered = resp.hovered();
                            if hovered && !active {
                                ui.painter().rect_filled(
                                    btn_rect.shrink2(Vec2::new(3.0_f32, 2.0_f32)),
                                    Rounding::same(5.0_f32),
                                    Color32::from_rgba_unmultiplied(255, 255, 255, 15),
                                );
                            }
                            let icon_col = if active {
                                ACCENT_HOVER
                            } else if hovered {
                                TEXT_PRIMARY
                            } else {
                                TEXT_SECONDARY
                            };
                            let icon_rect = Rect::from_center_size(
                                Pos2::new(btn_rect.center().x, btn_rect.center().y - 1.5_f32),
                                Vec2::splat(16.0_f32),
                            );
                            draw_tab_icon(ui.painter(), icon_rect, tab, icon_col);

                            if resp.on_hover_text(tab.tooltip()).clicked() && self.active_tab != tab {
                                self.active_tab = tab;
                                self.tab_anim = 0.0_f32;
                                self.quit_confirm_open = false;
                            }
                        }

                        // Smoothly sliding 16x2px razor-red underline indicator
                        let ind_cx = dock_inner.left() + slot_w * (self.dock_indicator_idx + 0.5_f32);
                        let ul = Rect::from_center_size(
                            Pos2::new(ind_cx, row_top + 32.0_f32),
                            Vec2::new(16.0_f32, 2.0_f32),
                        );
                        ui.painter().rect_filled(ul, Rounding::same(1.0_f32), ACCENT);
                    });
                });

                // 2. Flex Tool Content Area (14px side padding + subtle slide/fade on open & tab switch)
                let slide_sign = match config.edge {
                    DockEdge::Left => -1.0_f32,
                    _ => 1.0_f32,
                };
                let slide_px = (1.0_f32 - eased) * 14.0_f32 * slide_sign
                    + (1.0_f32 - Self::ease_out_cubic(self.tab_anim)) * 6.0_f32;
                let content_rect = Rect::from_min_max(
                    Pos2::new(rect.left() + 14.0_f32 + slide_px, header_rect.bottom() + 12.0_f32),
                    Pos2::new(rect.right() - 14.0_f32 + slide_px, dock_rect.top() - 10.0_f32),
                );
                if content_rect.height() > 20.0_f32 {
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(content_rect), |ui| {
                        ui.set_opacity((eased * Self::ease_out_cubic(self.tab_anim)).clamp(0.1_f32, 1.0_f32));
                        // Tight, centered compact Quit GemDex? card (no stretched outer box)
                        if self.quit_confirm_open {
                            let top_pad = ((ui.available_height() - 140.0_f32) * 0.5_f32).max(24.0_f32);
                            ui.add_space(top_pad);
                            ui.vertical_centered(|ui| {
                                egui::Frame::none()
                                    .fill(POPUP_OPAQUE)
                                    .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 26)))
                                    .inner_margin(egui::Margin::same(16.0_f32))
                                    .rounding(Rounding::same(6.0_f32))
                                    .show(ui, |ui| {
                                        ui.set_width(208.0_f32);
                                        ui.vertical_centered(|ui| {
                                            ui.label(
                                                RichText::new("Quit GemDex?")
                                                    .size(14.5_f32)
                                                    .strong()
                                                    .color(TEXT_PRIMARY),
                                            );
                                            ui.add_space(5.0_f32);
                                            ui.label(
                                                RichText::new("Removes edge handle and tray icon.")
                                                    .size(11.0_f32)
                                                    .color(TEXT_SECONDARY),
                                            );
                                            ui.add_space(14.0_f32);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 8.0_f32;
                                                let cancel_btn = egui::Button::new(
                                                    RichText::new("Cancel").size(12.0_f32).color(TEXT_PRIMARY),
                                                )
                                                .fill(btn_surface())
                                                .stroke(Stroke::new(1.0_f32, card_border()))
                                                .min_size(Vec2::new(100.0_f32, 30.0_f32))
                                                .rounding(Rounding::same(4.0_f32));
                                                if ui.add(cancel_btn).clicked() {
                                                    self.quit_confirm_open = false;
                                                }
                                                let quit_btn = egui::Button::new(
                                                    RichText::new("Quit").size(12.0_f32).strong().color(Color32::WHITE),
                                                )
                                                .fill(ACCENT)
                                                .stroke(Stroke::NONE)
                                                .min_size(Vec2::new(100.0_f32, 30.0_f32))
                                                .rounding(Rounding::same(4.0_f32));
                                                if ui.add(quit_btn).clicked() {
                                                    self.request_quit = true;
                                                }
                                            });
                                        });
                                    });
                            });
                            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                                self.quit_confirm_open = false;
                            }
                            return;
                        }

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
                }
            });
    }

    fn render_translator(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // If in-panel language picker is open, render opaque #18181B overlay directly inside drawer.
        if let Some(side) = self.lang_picker_open {
            let panel_title = match side {
                PickerSide::Source => "Source Language",
                PickerSide::Target => "Target Language",
            };
            let include_auto = matches!(side, PickerSide::Source);
            let mut close_picker = false;

            egui::Frame::none()
                .fill(POPUP_OPAQUE)
                .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 28)))
                .inner_margin(egui::Margin::same(10.0_f32))
                .rounding(Rounding::same(6.0_f32))
                .show(ui, |ui| {
                    ui.set_min_size(Vec2::new(ui.available_width(), 295.0_f32));
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(panel_title)
                                .size(12.5_f32)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (cx_rect, cx_resp) = ui.allocate_exact_size(
                                Vec2::new(22.0_f32, 22.0_f32),
                                egui::Sense::click(),
                            );
                            if cx_resp.hovered() {
                                ui.painter().rect_filled(cx_rect, Rounding::same(4.0_f32), card_hover());
                            }
                            draw_close_x(
                                ui.painter(),
                                cx_rect.center(),
                                if cx_resp.hovered() { TEXT_PRIMARY } else { TEXT_SECONDARY },
                                3.8_f32,
                            );
                            if cx_resp.clicked() {
                                close_picker = true;
                            }
                        });
                    });

                    ui.add_space(6.0_f32);
                    let search = match side {
                        PickerSide::Source => &mut self.translator.src_search,
                        PickerSide::Target => &mut self.translator.dst_search,
                    };
                    let search_resp = ui.add(
                        egui::TextEdit::singleline(search)
                            .hint_text("Search language or ISO code…")
                            .desired_width(f32::INFINITY)
                            .margin(egui::Margin::symmetric(8.0_f32, 6.0_f32)),
                    );
                    if self.lang_picker_just_opened {
                        search_resp.request_focus();
                        self.lang_picker_just_opened = false;
                    }

                    ui.add_space(6.0_f32);
                    Self::draw_divider(ui);
                    ui.add_space(4.0_f32);

                    let q = search.trim().to_lowercase();
                    let current_code = match side {
                        PickerSide::Source => self.translator.source_lang.clone(),
                        PickerSide::Target => self.translator.target_lang.clone(),
                    };

                    let mut chosen: Option<&'static str> = None;
                    egui::ScrollArea::vertical()
                        .id_salt("inpanel_lang_scroll")
                        .max_height(215.0_f32)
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
                                let is_selected = *code == current_code;
                                let row_text = format!("{label}  ({code})");
                                let row_btn = egui::Button::new(
                                    RichText::new(row_text)
                                        .size(12.0_f32)
                                        .color(if is_selected { ACCENT_HOVER } else { TEXT_PRIMARY }),
                                )
                                .fill(if is_selected {
                                    Color32::from_rgba_unmultiplied(255, 31, 31, 32)
                                } else {
                                    Color32::TRANSPARENT
                                })
                                .stroke(Stroke::NONE)
                                .rounding(Rounding::same(4.0_f32));
                                if ui
                                    .add_sized(Vec2::new(ui.available_width(), 26.0_f32), row_btn)
                                    .clicked()
                                {
                                    chosen = Some(*code);
                                }
                            }
                        });

                    if let Some(code) = chosen {
                        match side {
                            PickerSide::Source => {
                                self.translator.source_lang = code.to_string();
                                self.translator.src_search.clear();
                            }
                            PickerSide::Target => {
                                self.translator.target_lang = code.to_string();
                                self.translator.dst_search.clear();
                            }
                        }
                        self.translator.mark_dirty();
                        close_picker = true;
                    }
                });

            if close_picker || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.lang_picker_open = None;
            }
            return;
        }

        // Row 1: Language Bar (custom vector chevron & vector swap icon — zero Unicode UI glyphs)
        ui.horizontal(|ui| {
            let btn_w = (ui.available_width() - 42.0_f32) * 0.5_f32;
            let (src_rect, src_resp) =
                ui.allocate_exact_size(Vec2::new(btn_w, 28.0_f32), egui::Sense::click());
            ui.painter().rect_filled(
                src_rect,
                Rounding::same(4.0_f32),
                if src_resp.hovered() { card_hover() } else { card_bg() },
            );
            ui.painter().text(
                Pos2::new(src_rect.left() + 10.0_f32, src_rect.center().y),
                egui::Align2::LEFT_CENTER,
                translator::language_label(&self.translator.source_lang),
                egui::FontId::proportional(12.0_f32),
                TEXT_PRIMARY,
            );
            draw_chevron_down(
                ui.painter(),
                Pos2::new(src_rect.right() - 12.0_f32, src_rect.center().y),
                TEXT_SECONDARY,
            );
            if src_resp.clicked() {
                self.lang_picker_open = Some(PickerSide::Source);
                self.lang_picker_just_opened = true;
            }

            // Custom vector opposite-arrows swap icon
            let (swap_rect, swap_resp) =
                ui.allocate_exact_size(Vec2::new(30.0_f32, 28.0_f32), egui::Sense::click());
            let swap_bg = if swap_resp.hovered() { card_hover() } else { card_bg() };
            ui.painter().rect_filled(swap_rect, Rounding::same(4.0_f32), swap_bg);
            let sc = swap_rect.center();
            let sw_col = if swap_resp.hovered() { ACCENT_HOVER } else { TEXT_SECONDARY };
            let sw_s = Stroke::new(1.5_f32, sw_col);
            let y1 = sc.y - 3.0_f32;
            ui.painter().line_segment([Pos2::new(sc.x - 5.5_f32, y1), Pos2::new(sc.x + 5.5_f32, y1)], sw_s);
            ui.painter().line_segment([Pos2::new(sc.x + 2.8_f32, y1 - 2.6_f32), Pos2::new(sc.x + 5.5_f32, y1)], sw_s);
            ui.painter().line_segment([Pos2::new(sc.x + 2.8_f32, y1 + 2.6_f32), Pos2::new(sc.x + 5.5_f32, y1)], sw_s);
            let y2 = sc.y + 3.0_f32;
            ui.painter().line_segment([Pos2::new(sc.x - 5.5_f32, y2), Pos2::new(sc.x + 5.5_f32, y2)], sw_s);
            ui.painter().line_segment([Pos2::new(sc.x - 2.8_f32, y2 - 2.6_f32), Pos2::new(sc.x - 5.5_f32, y2)], sw_s);
            ui.painter().line_segment([Pos2::new(sc.x - 2.8_f32, y2 + 2.6_f32), Pos2::new(sc.x - 5.5_f32, y2)], sw_s);
            if swap_resp.on_hover_text("Swap languages").clicked() {
                self.translator.swap_languages();
            }

            let (dst_rect, dst_resp) =
                ui.allocate_exact_size(Vec2::new(btn_w, 28.0_f32), egui::Sense::click());
            ui.painter().rect_filled(
                dst_rect,
                Rounding::same(4.0_f32),
                if dst_resp.hovered() { card_hover() } else { card_bg() },
            );
            ui.painter().text(
                Pos2::new(dst_rect.left() + 10.0_f32, dst_rect.center().y),
                egui::Align2::LEFT_CENTER,
                translator::language_label(&self.translator.target_lang),
                egui::FontId::proportional(12.0_f32),
                TEXT_PRIMARY,
            );
            draw_chevron_down(
                ui.painter(),
                Pos2::new(dst_rect.right() - 12.0_f32, dst_rect.center().y),
                TEXT_SECONDARY,
            );
            if dst_resp.clicked() {
                self.lang_picker_open = Some(PickerSide::Target);
                self.lang_picker_just_opened = true;
            }
        });

        ui.add_space(10.0_f32);

        // Row 2: 96px-tall borderless elevated input card
        let resp = ui.add(
            egui::TextEdit::multiline(&mut self.translator.input)
                .hint_text("Type text (auto-translates in 400 ms)…")
                .min_size(Vec2::new(ui.available_width(), 96.0_f32))
                .margin(egui::Margin::same(10.0_f32))
                .font(egui::FontId::proportional(13.0_f32)),
        );
        if resp.changed() {
            self.translator.mark_dirty();
        }

        ui.add_space(10.0_f32);

        // Row 3: 120px-tall output card with spinner, RTL visual reversal, 2px left accent bar & live Copy
        let pending = self.translator.is_pending();
        let has_output = !self.translator.output.is_empty() && self.translator.error.is_none();
        let display_text = if let Some(err) = &self.translator.error {
            err.clone()
        } else if has_output {
            translator::format_visual_rtl(&self.translator.output, &self.translator.target_lang)
        } else {
            "Translation appears here".to_string()
        };

        let out_frame = egui::Frame::none()
            .fill(card_bg())
            .stroke(Stroke::NONE)
            .inner_margin(egui::Margin {
                left: if has_output { 14.0_f32 } else { 10.0_f32 },
                right: 10.0_f32,
                top: 10.0_f32,
                bottom: 8.0_f32,
            })
            .rounding(Rounding::same(6.0_f32))
            .show(ui, |ui| {
                ui.set_min_size(Vec2::new(ui.available_width(), 102.0_f32));
                ui.vertical(|ui| {
                    if pending {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(
                                RichText::new("Translating...")
                                    .size(12.5_f32)
                                    .color(TEXT_SECONDARY),
                            );
                        });
                    } else {
                        ui.label(
                            RichText::new(&display_text)
                                .size(13.0_f32)
                                .color(if has_output { TEXT_PRIMARY } else { TEXT_MUTED }),
                        );
                    }
                    ui.add_space((ui.available_height() - 26.0_f32).max(8.0_f32));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let copied_recently = self
                            .translator_copied_at
                            .map(|t| t.elapsed() <= Duration::from_millis(1500))
                            .unwrap_or(false);
                        let lbl = if copied_recently { "Copied" } else { "Copy" };
                        let copy_btn = egui::Button::new(
                            RichText::new(lbl).size(11.0_f32).color(if has_output {
                                if copied_recently {
                                    ACCENT_HOVER
                                } else {
                                    TEXT_PRIMARY
                                }
                            } else {
                                TEXT_MUTED
                            }),
                        )
                        .fill(if has_output { card_hover() } else { card_bg() })
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(52.0_f32, 26.0_f32))
                        .rounding(Rounding::same(4.0_f32));

                        if ui.add_enabled(has_output, copy_btn).clicked() {
                            let raw_logical = self.translator.output.clone();
                            self.copy_with_history(ctx, &raw_logical, "translation");
                            self.translator_copied_at = Some(Instant::now());
                        }
                    });
                });
            });

        if has_output && !pending {
            let r = out_frame.response.rect;
            let bar = Rect::from_min_max(
                Pos2::new(r.left(), r.top() + 6.0_f32),
                Pos2::new(r.left() + 2.0_f32, r.bottom() - 6.0_f32),
            );
            ui.painter().rect_filled(bar, Rounding::same(1.0_f32), ACCENT);
        }

        ui.add_space(10.0_f32);

        // Row 4: Footer status + Go button
        ui.horizontal(|ui| {
            let status = if pending {
                "Translating…".to_string()
            } else {
                format!("{} languages · auto", translator::LANGUAGES.len() - 1)
            };
            ui.label(RichText::new(status).size(11.0_f32).color(TEXT_MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if Self::primary_btn(ui, "Go").clicked() {
                    self.translator.trigger_now();
                }
            });
        });
    }

    fn eval_and_record_calc(&mut self) {
        let expr = self.calc_input.trim().to_string();
        if expr.is_empty() {
            return;
        }
        match calculator::eval(&expr) {
            Ok(v) => {
                let res = calculator::format_result(v);
                self.calc_expr_line = format!("{expr} =");
                self.calc_input = res.clone();
                self.calc_output = res.clone();
                self.calc_error = None;
                self.calc_just_evaluated = true;
                let entry = (expr.clone(), res);
                self.calc_history.retain(|(e, _)| e != &expr);
                self.calc_history.insert(0, entry);
                self.calc_history.truncate(4);
            }
            Err(msg) => {
                self.calc_error = Some(msg);
            }
        }
    }

    fn push_calc_token(&mut self, token: &str) {
        let is_op = matches!(token, "+" | "-" | "*" | "/");
        if self.calc_just_evaluated {
            if is_op {
                self.calc_just_evaluated = false;
            } else {
                self.calc_input.clear();
                self.calc_expr_line.clear();
                self.calc_just_evaluated = false;
            }
        }
        if self.calc_input == "0" && !is_op && token != "." {
            self.calc_input.clear();
        }
        self.calc_input.push_str(token);
        self.calc_error = None;
    }

    fn render_calculator(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Windows-style single clean display card: muted expression line on top, big readout below.
        let display_frame = egui::Frame::none()
            .fill(card_bg())
            .stroke(Stroke::new(1.0_f32, card_border()))
            .inner_margin(egui::Margin::symmetric(12.0_f32, 10.0_f32))
            .rounding(Rounding::same(6.0_f32))
            .show(ui, |ui| {
                // Muted top expression line (shown after pressing = or Enter)
                ui.horizontal(|ui| {
                    let copy_val = self.calc_input.clone();
                    self.subtle_copy_btn(ui, ctx, &copy_val, "value");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let top_txt = if let Some(err) = &self.calc_error {
                            RichText::new(err).monospace().size(11.0_f32).color(ACCENT_HOVER)
                        } else {
                            RichText::new(&self.calc_expr_line)
                                .monospace()
                                .size(11.5_f32)
                                .color(TEXT_MUTED)
                        };
                        ui.label(top_txt);
                    });
                });

                ui.add_space(4.0_f32);

                // Big main readout (shows typed expression or evaluated result after =)
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.calc_input)
                        .id_salt("calc_expr_input")
                        .horizontal_align(egui::Align::Max)
                        .desired_width(f32::INFINITY)
                        .frame(false)
                        .font(egui::FontId::monospace(24.0_f32)),
                );
                if resp.changed() {
                    self.calc_error = None;
                    self.calc_just_evaluated = false;
                }
                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    self.eval_and_record_calc();
                }

                // Raw keyboard support when TextEdit isn't focused
                if !resp.has_focus() {
                    let mut tokens = Vec::new();
                    let mut do_eval = false;
                    let mut do_bs = false;
                    let mut do_clear = false;
                    ctx.input(|i| {
                        for ev in &i.events {
                            if let egui::Event::Text(t) = ev {
                                for ch in t.chars() {
                                    if ch.is_ascii_digit()
                                        || matches!(ch, '+' | '-' | '*' | '/' | '.' | '(' | ')')
                                    {
                                        tokens.push(ch.to_string());
                                    }
                                }
                            }
                        }
                        if i.key_pressed(egui::Key::Backspace) {
                            do_bs = true;
                        }
                        if i.key_pressed(egui::Key::Escape) {
                            do_clear = true;
                        }
                        if i.key_pressed(egui::Key::Enter) {
                            do_eval = true;
                        }
                    });
                    for t in tokens {
                        self.push_calc_token(&t);
                    }
                    if do_bs {
                        self.calc_input.pop();
                        if self.calc_input.is_empty() {
                            self.calc_input = "0".to_string();
                        }
                        self.calc_error = None;
                    }
                    if do_clear {
                        self.calc_input = "0".to_string();
                        self.calc_expr_line.clear();
                        self.calc_output = "0".to_string();
                        self.calc_error = None;
                        self.calc_just_evaluated = false;
                    }
                    if do_eval {
                        self.eval_and_record_calc();
                    }
                }
            });

        if self.calc_error.is_none() && self.calc_just_evaluated {
            let r = display_frame.response.rect;
            let bar = Rect::from_min_max(
                Pos2::new(r.left() + 1.0_f32, r.top() + 6.0_f32),
                Pos2::new(r.left() + 3.0_f32, r.bottom() - 6.0_f32),
            );
            ui.painter().rect_filled(bar, Rounding::same(1.0_f32), ACCENT);
        }

        ui.add_space(10.0_f32);

        // Clean 4×5 interactive keypad
        let rows: [[(&str, &str); 4]; 5] = [
            [("C", "C"), ("(", "("), (")", ")"), ("BS", "BS")],
            [("7", "7"), ("8", "8"), ("9", "9"), ("÷", "/")],
            [("4", "4"), ("5", "5"), ("6", "6"), ("×", "*")],
            [("1", "1"), ("2", "2"), ("3", "3"), ("−", "-")],
            [("0", "0"), (".", "."), ("=", "="), ("+", "+")],
        ];

        let gap = 6.0_f32;
        let btn_w = (ui.available_width() - gap * 3.0_f32) * 0.25_f32;
        let btn_h = 38.0_f32;

        for row in rows {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (label, token) in row {
                    let is_eq = token == "=";
                    let is_clear = token == "C";
                    let is_op = matches!(token, "/" | "*" | "-" | "+");
                    let (btn_rect, resp) =
                        ui.allocate_exact_size(Vec2::new(btn_w, btn_h), egui::Sense::click());
                    let bg = if is_eq {
                        if resp.hovered() { ACCENT_HOVER } else { ACCENT }
                    } else if resp.hovered() {
                        card_hover()
                    } else if is_op || is_clear {
                        btn_surface()
                    } else {
                        card_bg()
                    };
                    let fg = if is_eq {
                        Color32::WHITE
                    } else if is_clear {
                        ACCENT_HOVER
                    } else {
                        TEXT_PRIMARY
                    };
                    ui.painter().rect_filled(btn_rect, Rounding::same(4.0_f32), bg);
                    if !is_eq {
                        ui.painter().rect_stroke(
                            btn_rect,
                            Rounding::same(4.0_f32),
                            Stroke::new(1.0_f32, card_border()),
                        );
                    }
                    if token == "BS" {
                        draw_backspace_icon(ui.painter(), btn_rect.center(), fg);
                    } else {
                        ui.painter().text(
                            btn_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            label,
                            egui::FontId::monospace(14.5_f32),
                            fg,
                        );
                    }

                    if resp.clicked() {
                        match token {
                            "C" => {
                                self.calc_input = "0".to_string();
                                self.calc_expr_line.clear();
                                self.calc_output = "0".to_string();
                                self.calc_error = None;
                                self.calc_just_evaluated = false;
                            }
                            "BS" => {
                                self.calc_input.pop();
                                if self.calc_input.is_empty() {
                                    self.calc_input = "0".to_string();
                                }
                                self.calc_error = None;
                                self.calc_just_evaluated = false;
                            }
                            "=" => self.eval_and_record_calc(),
                            ch => self.push_calc_token(ch),
                        }
                    }
                }
            });
            ui.add_space(gap);
        }
    }

    fn render_time_converter(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(
            RichText::new("Your local time (HH:MM):")
                .size(11.0_f32)
                .color(TEXT_MUTED),
        );
        ui.add_space(4.0_f32);
        ui.horizontal(|ui| {
            let input_w = (ui.available_width() - 62.0_f32).max(120.0_f32);
            ui.add(
                egui::TextEdit::singleline(&mut self.time_input)
                    .hint_text("blank = now")
                    .desired_width(input_w)
                    .margin(egui::Margin::symmetric(10.0_f32, 7.0_f32))
                    .font(egui::FontId::monospace(13.0_f32)),
            );
            let now_btn = egui::Button::new(RichText::new("Now").size(11.0_f32).color(TEXT_PRIMARY))
                .fill(btn_surface())
                .stroke(Stroke::new(1.0_f32, card_border()))
                .min_size(Vec2::new(50.0_f32, 30.0_f32))
                .rounding(Rounding::same(4.0_f32));
            if ui.add(now_btn).clicked() {
                self.time_input.clear();
            }
        });

        ui.add_space(12.0_f32);

        match time_converter::parse_base_time(&self.time_input) {
            Ok(base_utc) => {
                if self.time_input.trim().is_empty() {
                    ctx.request_repaint_after(Duration::from_secs(1));
                }
                let local_day = Local::now().date_naive().num_days_from_ce();
                let presets = time_converter::PRESETS;
                egui::Grid::new("tz_grid")
                    .num_columns(2)
                    .spacing([8.0_f32, 8.0_f32])
                    .show(ui, |ui| {
                        let card_size = Vec2::new(150.0_f32, 62.0_f32);
                        for (idx, (label, iana)) in presets.iter().enumerate() {
                            let display_name = match *label {
                                "IST" => "IST (India)",
                                "EST" => "EST (New York)",
                                "PST" => "PST (LA)",
                                "GMT" => "GMT (London)",
                                "JST" => "JST (Tokyo)",
                                other => other,
                            };
                            let tz: Tz = iana.parse().unwrap_or(chrono_tz::UTC);
                            let converted = base_utc.with_timezone(&tz);
                            let time_str = converted.format("%H:%M").to_string();
                            let day_diff = converted.date_naive().num_days_from_ce() - local_day;
                            let delta = match day_diff {
                                1 => Some("+1d"),
                                -1 => Some("-1d"),
                                _ => None,
                            };

                            let (cell_rect, resp) =
                                ui.allocate_exact_size(card_size, egui::Sense::click());
                            let bg = if resp.hovered() { card_hover() } else { card_bg() };
                            ui.painter().rect_filled(cell_rect, Rounding::same(6.0_f32), bg);
                            ui.painter().rect_stroke(
                                cell_rect,
                                Rounding::same(6.0_f32),
                                Stroke::new(1.0_f32, card_border()),
                            );

                            let zone_pos = Pos2::new(cell_rect.left() + 10.0_f32, cell_rect.top() + 10.0_f32);
                            ui.painter().text(
                                zone_pos,
                                egui::Align2::LEFT_TOP,
                                display_name,
                                egui::FontId::proportional(11.0_f32),
                                if *label == "IST" { ACCENT_HOVER } else { TEXT_SECONDARY },
                            );

                            if let Some(d) = delta {
                                ui.painter().text(
                                    Pos2::new(cell_rect.right() - 10.0_f32, cell_rect.top() + 11.0_f32),
                                    egui::Align2::RIGHT_TOP,
                                    d,
                                    egui::FontId::monospace(10.0_f32),
                                    TEXT_MUTED,
                                );
                            }

                            ui.painter().text(
                                Pos2::new(cell_rect.left() + 12.0_f32, cell_rect.bottom() - 12.0_f32),
                                egui::Align2::LEFT_BOTTOM,
                                &time_str,
                                egui::FontId::monospace(16.0_f32),
                                TEXT_PRIMARY,
                            );

                            if resp.on_hover_text("Click to copy").clicked() {
                                let copy_txt = format!("{label} {}", converted.format("%Y-%m-%d %H:%M"));
                                self.copy_with_history(ctx, &copy_txt, label);
                            }

                            if idx % 2 == 1 {
                                ui.end_row();
                            }
                        }
                    });
                let _ = Utc::now();
            }
            Err(err) => {
                ui.label(RichText::new(err).size(11.5_f32).color(ACCENT_HOVER));
            }
        }
    }

    fn render_unit_converter(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Flat text category tabs with tiny red underline
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0_f32;
            for &cat in UnitCategory::ALL {
                let active = self.unit_category == cat;
                let (rect, resp) = ui.allocate_exact_size(
                    Vec2::new(38.0_f32, 26.0_f32),
                    egui::Sense::click(),
                );
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    cat.label(),
                    egui::FontId::proportional(12.0_f32),
                    if active { TEXT_PRIMARY } else { TEXT_SECONDARY },
                );
                if active {
                    let ul = Rect::from_center_size(
                        Pos2::new(rect.center().x, rect.bottom() - 1.0_f32),
                        Vec2::new(20.0_f32, 2.0_f32),
                    );
                    ui.painter().rect_filled(ul, Rounding::same(1.0_f32), ACCENT);
                }
                if resp.clicked() {
                    self.unit_category = cat;
                    self.unit_from = cat.units()[0].to_string();
                }
            }
        });

        ui.add_space(10.0_f32);

        ui.horizontal(|ui| {
            let input_w = (ui.available_width() - 96.0_f32).max(110.0_f32);
            ui.add(
                egui::TextEdit::singleline(&mut self.unit_input)
                    .desired_width(input_w)
                    .margin(egui::Margin::symmetric(10.0_f32, 8.0_f32))
                    .font(egui::FontId::monospace(14.0_f32)),
            );
            let units = self.unit_category.units();
            egui::ComboBox::from_id_salt("unit_from_cb")
                .width(78.0_f32)
                .selected_text(&self.unit_from)
                .show_ui(ui, |ui| {
                    ui.visuals_mut().window_fill = POPUP_OPAQUE;
                    for &u in units {
                        ui.selectable_value(&mut self.unit_from, u.to_string(), u);
                    }
                });
        });

        ui.add_space(10.0_f32);

        match self.unit_input.trim().parse::<f64>() {
            Ok(val) => {
                let rows = unit_converter::convert_all(self.unit_category, val, &self.unit_from);
                egui::Frame::none()
                    .fill(card_bg())
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(12.0_f32, 4.0_f32))
                    .rounding(Rounding::same(6.0_f32))
                    .show(ui, |ui| {
                        for (i, (u, converted)) in rows.iter().enumerate() {
                            if i > 0 {
                                Self::draw_divider(ui);
                            }
                            let val_txt = unit_converter::format_unit_val(*converted);
                            let full_copy = format!("{val_txt} {u}");
                            let (row_rect, resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 34.0_f32),
                                egui::Sense::click(),
                            );
                            if resp.hovered() {
                                ui.painter().rect_filled(row_rect, Rounding::same(4.0_f32), card_hover());
                            }
                            ui.painter().text(
                                Pos2::new(row_rect.left() + 4.0_f32, row_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                *u,
                                egui::FontId::proportional(12.0_f32),
                                if *u == self.unit_from { ACCENT_HOVER } else { TEXT_SECONDARY },
                            );
                            ui.painter().text(
                                Pos2::new(row_rect.right() - 4.0_f32, row_rect.center().y),
                                egui::Align2::RIGHT_CENTER,
                                &val_txt,
                                egui::FontId::monospace(13.0_f32),
                                TEXT_PRIMARY,
                            );
                            if resp.on_hover_text("Click to copy").clicked() {
                                self.copy_with_history(ctx, &full_copy, u);
                            }
                        }
                    });
            }
            Err(_) => {
                ui.label(RichText::new("Enter a valid number").size(12.0_f32).color(TEXT_MUTED));
            }
        }
    }

    fn render_scratchpad(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let editor_h = (ui.available_height() - 36.0_f32).max(160.0_f32);
        let resp = ui.add(
            egui::TextEdit::multiline(&mut self.scratchpad_text)
                .hint_text("Quick notes — auto-saves locally…")
                .min_size(Vec2::new(ui.available_width(), editor_h))
                .margin(egui::Margin::same(10.0_f32))
                .font(egui::FontId::monospace(12.5_f32)),
        );
        if resp.changed() {
            self.scratchpad_dirty = Some(Instant::now());
        }

        ui.add_space(8.0_f32);
        ui.horizontal(|ui| {
            let status = if self.scratchpad_dirty.is_some() {
                "Saving…".to_string()
            } else {
                format!("Saved · {} chars", self.scratchpad_text.chars().count())
            };
            ui.label(RichText::new(status).size(11.0_f32).color(TEXT_MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let clear_btn = egui::Button::new(RichText::new("Clear").size(11.0_f32).color(TEXT_SECONDARY))
                    .fill(Color32::TRANSPARENT)
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::new(42.0_f32, 26.0_f32))
                    .rounding(Rounding::same(4.0_f32));
                if ui.add(clear_btn).clicked() {
                    self.scratchpad_text.clear();
                    let _ = scratchpad::save("");
                    self.scratchpad_dirty = None;
                }
                let note = self.scratchpad_text.clone();
                self.subtle_copy_btn(ui, ctx, &note, "note");
            });
        });
    }

    fn render_clipboard(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.clipboard.draft_pin)
                    .hint_text("Pin a snippet…")
                    .desired_width(ui.available_width() - 52.0_f32)
                    .margin(egui::Margin::symmetric(10.0_f32, 6.0_f32))
                    .font(egui::FontId::monospace(12.0_f32)),
            );
            if Self::primary_btn(ui, "Pin").clicked() {
                let text = self.clipboard.draft_pin.clone();
                self.clipboard.pin(&text);
                self.clipboard.draft_pin.clear();
            }
        });

        ui.add_space(12.0_f32);
        ui.label(RichText::new("PINNED").size(10.5_f32).color(TEXT_MUTED));
        ui.add_space(4.0_f32);

        if self.clipboard.pins.is_empty() {
            ui.label(RichText::new("No pinned snippets yet.").size(11.5_f32).color(TEXT_MUTED));
        } else {
            let mut to_remove = None;
            for (i, pin) in self.clipboard.pins.clone().iter().enumerate() {
                egui::Frame::none()
                    .fill(card_bg())
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(10.0_f32, 6.0_f32))
                    .rounding(Rounding::same(6.0_f32))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let (dot, _) = ui.allocate_exact_size(Vec2::splat(6.0_f32), egui::Sense::hover());
                            ui.painter().circle_filled(dot.center(), 2.5_f32, ACCENT);
                            let preview: String = pin.chars().take(28).collect();
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(preview).monospace().size(11.5_f32).color(TEXT_PRIMARY),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Click to copy")
                                .clicked()
                            {
                                self.copy_with_history(ctx, pin, "pin");
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let (ux_rect, ux_resp) = ui.allocate_exact_size(
                                    Vec2::new(20.0_f32, 20.0_f32),
                                    egui::Sense::click(),
                                );
                                draw_close_x(
                                    ui.painter(),
                                    ux_rect.center(),
                                    if ux_resp.hovered() { ACCENT_HOVER } else { TEXT_MUTED },
                                    3.2_f32,
                                );
                                if ux_resp.on_hover_text("Unpin").clicked() {
                                    to_remove = Some(i);
                                }
                            });
                        });
                    });
                ui.add_space(4.0_f32);
            }
            if let Some(idx) = to_remove {
                self.clipboard.unpin(idx);
            }
        }

        ui.add_space(10.0_f32);
        ui.label(RichText::new("RECENT").size(10.5_f32).color(TEXT_MUTED));
        ui.add_space(4.0_f32);

        if self.clipboard.history.is_empty() {
            ui.label(
                RichText::new("Copy any tool result to build history.")
                    .size(11.5_f32)
                    .color(TEXT_MUTED),
            );
        } else {
            for item in self.clipboard.history.clone() {
                egui::Frame::none()
                    .fill(card_bg())
                    .stroke(Stroke::NONE)
                    .inner_margin(egui::Margin::symmetric(10.0_f32, 5.0_f32))
                    .rounding(Rounding::same(6.0_f32))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let preview: String = item.chars().take(26).collect();
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(preview).monospace().size(11.5_f32).color(TEXT_SECONDARY),
                                    )
                                    .frame(false),
                                )
                                .on_hover_text("Click to copy")
                                .clicked()
                            {
                                self.copy_with_history(ctx, &item, "snippet");
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add(egui::Button::new(RichText::new("Pin").size(10.5_f32).color(ACCENT_HOVER)).frame(false))
                                    .clicked()
                                {
                                    self.clipboard.pin(&item);
                                }
                            });
                        });
                    });
                ui.add_space(4.0_f32);
            }
        }
    }

    fn render_text_utils(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.add(
            egui::TextEdit::multiline(&mut self.text_input)
                .hint_text("Paste or type text to transform…")
                .min_size(Vec2::new(ui.available_width(), 88.0_f32))
                .margin(egui::Margin::same(10.0_f32))
                .font(egui::FontId::monospace(12.5_f32)),
        );

        ui.add_space(10.0_f32);

        // 2x4 action pill grid
        let actions = [
            "UPPER", "lower", "Title", "Trim",
            "JSON Pretty", "JSON Min", "Base64", "URL Enc",
        ];
        egui::Grid::new("text_util_grid")
            .num_columns(4)
            .spacing(Vec2::new(6.0_f32, 6.0_f32))
            .show(ui, |ui| {
                let w = (ui.available_width() - 18.0_f32) * 0.25_f32;
                for (idx, label) in actions.iter().enumerate() {
                    let btn = egui::Button::new(RichText::new(*label).size(10.5_f32).color(TEXT_PRIMARY))
                        .fill(card_bg())
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(w, 28.0_f32))
                        .rounding(Rounding::same(4.0_f32));
                    if ui.add(btn).clicked() {
                        self.text_error = None;
                        let res = match *label {
                            "UPPER" => Ok(self.text_input.to_uppercase()),
                            "lower" => Ok(self.text_input.to_lowercase()),
                            "Title" => Ok(text_utils::to_title_case(&self.text_input)),
                            "Trim" => Ok(text_utils::trim_strip(&self.text_input)),
                            "JSON Pretty" => text_utils::json_pretty(&self.text_input),
                            "JSON Min" => text_utils::json_minify(&self.text_input),
                            "Base64" => Ok(text_utils::base64_encode(&self.text_input)),
                            "URL Enc" => Ok(text_utils::url_encode(&self.text_input)),
                            _ => Ok(self.text_input.clone()),
                        };
                        match res {
                            Ok(out) => self.text_input = out,
                            Err(e) => self.text_error = Some(e),
                        }
                    }
                    if idx % 4 == 3 {
                        ui.end_row();
                    }
                }
            });

        if let Some(err) = &self.text_error {
            ui.add_space(6.0_f32);
            ui.label(RichText::new(err).size(11.0_f32).color(ACCENT_HOVER));
        }

        ui.add_space(10.0_f32);
        ui.horizontal(|ui| {
            let (words, chars) = text_utils::counts(&self.text_input);
            ui.label(RichText::new(format!("{words} words · {chars} chars")).size(11.0_f32).color(TEXT_MUTED));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let txt = self.text_input.clone();
                self.subtle_copy_btn(ui, ctx, &txt, "text");
            });
        });
    }

    fn render_extras(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Top half: Eyedropper
        ui.label(RichText::new("EYEDROPPER").size(10.5_f32).color(TEXT_MUTED));
        ui.add_space(6.0_f32);
        let c = self.picked_color.unwrap_or(RgbColor { r: 255, g: 31, b: 31 });
        egui::Frame::none()
            .fill(card_bg())
            .stroke(Stroke::NONE)
            .inner_margin(egui::Margin::same(10.0_f32))
            .rounding(Rounding::same(6.0_f32))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (swatch, sw_resp) =
                        ui.allocate_exact_size(Vec2::splat(46.0_f32), egui::Sense::click());
                    ui.painter().rect_filled(swatch, Rounding::same(6.0_f32), Color32::from_rgb(c.r, c.g, c.b));
                    if sw_resp.on_hover_text("Copy HEX").clicked() {
                        let hex = c.hex();
                        self.copy_with_history(ctx, &hex, &hex);
                    }
                    ui.add_space(6.0_f32);
                    ui.vertical(|ui| {
                        let hex = c.hex();
                        let rgb = c.rgb_string();
                        if ui.add(egui::Button::new(RichText::new(&hex).monospace().size(13.0_f32).color(TEXT_PRIMARY)).frame(false)).clicked() {
                            self.copy_with_history(ctx, &hex, "HEX");
                        }
                        if ui.add(egui::Button::new(RichText::new(&rgb).monospace().size(11.0_f32).color(TEXT_SECONDARY)).frame(false)).clicked() {
                            self.copy_with_history(ctx, &rgb, "RGB");
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let lbl = if self.sampling_color {
                            "Cancel"
                        } else {
                            "Start Picking"
                        };
                        if Self::primary_btn(ui, lbl).clicked() {
                            self.sampling_color = !self.sampling_color;
                        }
                    });
                });
                if self.sampling_color {
                    ui.add_space(6.0_f32);
                    ui.label(
                        RichText::new("Move cursor anywhere · Space / Enter to lock & copy · Esc cancel")
                            .size(10.5_f32)
                            .color(ACCENT_HOVER),
                    );
                }
            });

        ui.add_space(16.0_f32);
        Self::draw_divider(ui);
        ui.add_space(14.0_f32);

        // Bottom half: Mini Focus Timer
        ui.label(RichText::new("FOCUS TIMER").size(10.5_f32).color(TEXT_MUTED));
        ui.add_space(4.0_f32);
        ui.label(
            RichText::new(self.timer.formatted())
                .monospace()
                .size(28.0_f32)
                .strong()
                .color(if self.timer.running { ACCENT_HOVER } else { TEXT_PRIMARY }),
        );
        ui.add_space(8.0_f32);
        ui.horizontal(|ui| {
            for mins in [5u64, 15, 25] {
                let pbtn = egui::Button::new(RichText::new(format!("{mins}m")).monospace().size(11.0_f32).color(TEXT_SECONDARY))
                    .fill(card_bg())
                    .stroke(Stroke::NONE)
                    .min_size(Vec2::new(38.0_f32, 26.0_f32))
                    .rounding(Rounding::same(4.0_f32));
                if ui.add(pbtn).clicked() {
                    self.timer.set_minutes(mins);
                }
            }
            ui.add_space(4.0_f32);
            let lbl = if self.timer.running { "Pause" } else { "Start" };
            if Self::primary_btn(ui, lbl).clicked() {
                self.timer.toggle();
            }
            let reset_btn = egui::Button::new(RichText::new("Reset").size(11.0_f32).color(TEXT_MUTED))
                .fill(Color32::TRANSPARENT)
                .stroke(Stroke::NONE)
                .min_size(Vec2::new(42.0_f32, 26.0_f32))
                .rounding(Rounding::same(4.0_f32));
            if ui.add(reset_btn).clicked() {
                self.timer.reset();
            }
        });
    }
}
