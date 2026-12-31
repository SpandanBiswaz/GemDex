use crate::config::GemDexConfig;
use crate::tools::clipboard::ClipboardState;
use crate::tools::extras::{self, FocusTimer, RgbColor};
use crate::tools::text_utils;
use crate::tools::time_converter;
use crate::tools::translator::{self, TranslatorState};
use crate::tools::unit_converter::{self, UnitCategory};
use crate::tools::{calculator, scratchpad};
use chrono::Utc;
use eframe::egui::{self, Color32, RichText, Rounding, Stroke, Vec2};
use std::time::{Duration, Instant};

const BG_DARK: Color32 = Color32::from_rgb(20, 20, 20);
const BG_SURFACE: Color32 = Color32::from_rgb(26, 26, 26);
const BORDER: Color32 = Color32::from_rgba_premultiplied(20, 20, 20, 20);
const BORDER_CRISP: Color32 = Color32::from_rgb(42, 42, 44);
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

    fn glyph(self) -> &'static str {
        match self {
            Self::Translate => "TR",
            Self::Calc => "==",
            Self::Time => "TM",
            Self::Units => "UN",
            Self::Scratchpad => "NT",
            Self::Clipboard => "CP",
            Self::TextUtils => "TX",
            Self::Extras => "PK",
        }
    }

    fn tooltip(self) -> &'static str {
        match self {
            Self::Translate => "Translator (debounced HTTP)",
            Self::Calc => "Offline Calculator (meval)",
            Self::Time => "Time Converter (chrono-tz)",
            Self::Units => "Unit Converter (Data/CSS/Temp/Len/Wt)",
            Self::Scratchpad => "Scratchpad (auto-saved note)",
            Self::Clipboard => "Clipboard Pins & History",
            Self::TextUtils => "Text Utils (case, JSON, B64, URL)",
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

/// Acrylic-blur slide-out drawer with ease-out cubic animation (~180ms)
/// and a slim icon-only tab rail for all 8 built-in tools.
pub struct DrawerPanel {
    pub open: bool,
    progress: f32,
    active_tab: ToolTab,
    copied_toast: Option<(String, Instant)>,

    // Tool states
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
            open: true,
            progress: 1.0,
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
    fn ease_out_cubic(t: f32) -> f32 {
        let inv = 1.0 - t.clamp(0.0, 1.0);
        1.0 - inv * inv * inv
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
                .size(11.0)
                .color(TEXT_PRIMARY),
        )
        .fill(BG_SURFACE)
        .stroke(Stroke::new(1.0, BORDER_CRISP))
        .rounding(Rounding::same(3.0));
        if ui.add(btn).clicked() {
            self.copy_with_history(ctx, text, label);
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, _config: &GemDexConfig) {
        // Tick focus timer even when drawer is closed or on another tab.
        if self.timer.tick() {
            ctx.request_repaint_after(Duration::from_millis(250));
        }

        // Poll background translator thread & debounce timer.
        if self.translator.poll() {
            ctx.request_repaint_after(Duration::from_millis(40));
        }

        // Auto-save scratchpad after short idle delay.
        if let Some(since) = self.scratchpad_dirty {
            if since.elapsed() >= Duration::from_millis(500) {
                let _ = scratchpad::save(&self.scratchpad_text);
                self.scratchpad_dirty = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
        }

        // Live color sampling when eyedropper is armed.
        if self.sampling_color {
            if let Some(c) = extras::pick_color_at_cursor() {
                self.picked_color = Some(c);
            }
            let pressed = ctx.input(|i| i.pointer.primary_clicked() || i.key_pressed(egui::Key::Enter));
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

        // Ease-out cubic drawer animation (~180 ms).
        let dt = ctx.input(|i| i.unstable_dt).min(0.05);
        let speed = dt / 0.180;
        if self.open {
            self.progress = (self.progress + speed).min(1.0);
        } else {
            self.progress = (self.progress - speed).max(0.0);
        }
        if self.progress <= 0.0 {
            return;
        }
        if self.progress < 1.0 {
            ctx.request_repaint();
        }
        let _eased = Self::ease_out_cubic(self.progress);

        // Expire toast notification.
        if let Some((_, ts)) = &self.copied_toast {
            if ts.elapsed() > Duration::from_secs(2) {
                self.copied_toast = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(200));
            }
        }

        let panel_frame = egui::Frame::none()
            .fill(Color32::from_rgba_unmultiplied(20, 20, 20, 224))
            .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 20)))
            .inner_margin(egui::Margin::same(10.0))
            .rounding(Rounding::same(4.0));

        egui::CentralPanel::default().frame(panel_frame).show(ctx, |ui| {
            // Thin razor-red Focus Timer progress bar along the top edge.
            let progress = self.timer.progress();
            if self.timer.running || progress > 0.0 {
                let (bar_rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 2.5), egui::Sense::hover());
                ui.painter().rect_filled(bar_rect, Rounding::ZERO, BORDER_CRISP);
                let mut fill_rect = bar_rect;
                fill_rect.set_width(bar_rect.width() * progress);
                ui.painter().rect_filled(fill_rect, Rounding::ZERO, ACCENT);
                ui.add_space(4.0);
            }

            // Header row: Brand + Active Tool Title + Toast / Timer Pill
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("◆")
                        .color(ACCENT)
                        .strong()
                        .size(13.0),
                );
                ui.label(
                    RichText::new(self.active_tab.title())
                        .color(TEXT_PRIMARY)
                        .strong()
                        .size(13.5),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some((msg, _)) = &self.copied_toast {
                        ui.label(
                            RichText::new(msg)
                                .monospace()
                                .size(10.0)
                                .color(ACCENT_LIGHT),
                        );
                    } else if self.timer.running {
                        ui.label(
                            RichText::new(self.timer.formatted())
                                .monospace()
                                .size(10.5)
                                .color(ACCENT_LIGHT),
                        );
                    } else {
                        ui.label(
                            RichText::new("GemDex")
                                .monospace()
                                .size(10.0)
                                .color(TEXT_MUTED),
                        );
                    }
                });
            });

            ui.add_space(6.0);

            // Slim icon-only tab rail for all 8 tools
            egui::Frame::none()
                .fill(BG_DARK)
                .stroke(Stroke::new(1.0, BORDER_CRISP))
                .inner_margin(egui::Margin::symmetric(3.0, 3.0))
                .rounding(Rounding::same(3.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::new(2.0, 0.0);
                        let avail = ui.available_width();
                        let tab_w = ((avail - 14.0) / ToolTab::ALL.len() as f32).max(28.0);
                        for &tab in ToolTab::ALL {
                            let active = self.active_tab == tab;
                            let fill = if active {
                                Color32::from_rgba_unmultiplied(255, 31, 31, 46)
                            } else {
                                Color32::TRANSPARENT
                            };
                            let stroke = if active {
                                Stroke::new(1.0, ACCENT)
                            } else {
                                Stroke::NONE
                            };
                            let fg = if active { ACCENT_LIGHT } else { TEXT_MUTED };
                            let btn = egui::Button::new(
                                RichText::new(tab.glyph()).monospace().size(10.5).color(fg),
                            )
                            .min_size(Vec2::new(tab_w, 24.0))
                            .fill(fill)
                            .stroke(stroke)
                            .rounding(Rounding::same(2.0));
                            if ui.add(btn).on_hover_text(tab.tooltip()).clicked() {
                                self.active_tab = tab;
                            }
                        }
                    });
                });

            ui.add_space(8.0);

            // Tool Body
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

        let _ = BORDER;
    }

    fn output_box(ui: &mut egui::Ui, text: &str, is_error: bool) {
        let bg = if is_error {
            Color32::from_rgba_unmultiplied(120, 20, 20, 45)
        } else {
            Color32::from_rgba_unmultiplied(255, 31, 31, 18)
        };
        let stroke_col = if is_error {
            Color32::from_rgba_unmultiplied(255, 61, 61, 110)
        } else {
            Color32::from_rgba_unmultiplied(255, 31, 31, 75)
        };
        egui::Frame::none()
            .fill(bg)
            .stroke(Stroke::new(1.0, stroke_col))
            .inner_margin(egui::Margin::same(8.0))
            .rounding(Rounding::same(3.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new(text)
                        .monospace()
                        .size(12.0)
                        .color(if is_error { TEXT_MUTED } else { ACCENT_LIGHT }),
                );
            });
    }

    fn render_translator(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            let mut src = self.translator.source_lang.clone();
            egui::ComboBox::from_id_salt("tr_src")
                .width(72.0)
                .selected_text(
                    translator::LANGUAGES
                        .iter()
                        .find(|(c, _)| *c == src)
                        .map(|(_, l)| *l)
                        .unwrap_or("Auto"),
                )
                .show_ui(ui, |ui| {
                    for (code, label) in translator::LANGUAGES {
                        if ui.selectable_value(&mut src, (*code).to_string(), *label).changed() {
                            self.translator.source_lang = src.clone();
                            self.translator.mark_dirty();
                        }
                    }
                });

            if ui
                .add(
                    egui::Button::new(RichText::new("⇄").monospace().size(12.0).color(ACCENT_LIGHT))
                        .fill(BG_SURFACE)
                        .stroke(Stroke::new(1.0, BORDER_CRISP))
                        .rounding(Rounding::same(2.0)),
                )
                .on_hover_text("Swap languages")
                .clicked()
            {
                self.translator.swap_languages();
            }

            let mut dst = self.translator.target_lang.clone();
            egui::ComboBox::from_id_salt("tr_dst")
                .width(64.0)
                .selected_text(
                    translator::LANGUAGES
                        .iter()
                        .find(|(c, _)| *c == dst)
                        .map(|(_, l)| *l)
                        .unwrap_or("ES"),
                )
                .show_ui(ui, |ui| {
                    for (code, label) in translator::LANGUAGES {
                        if *code == "auto" {
                            continue;
                        }
                        if ui.selectable_value(&mut dst, (*code).to_string(), *label).changed() {
                            self.translator.target_lang = dst.clone();
                            self.translator.mark_dirty();
                        }
                    }
                });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.translator.loading {
                    ui.label(RichText::new("...").monospace().size(11.0).color(ACCENT_LIGHT));
                }
            });
        });

        ui.add_space(6.0);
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

        ui.add_space(6.0);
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

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let out_copy = self.translator.output.clone();
            self.copy_button(ui, ctx, &out_copy, "translation");
            if ui
                .add(
                    egui::Button::new(RichText::new("Go").monospace().size(11.0).color(Color32::WHITE))
                        .fill(ACCENT)
                        .rounding(Rounding::same(3.0)),
                )
                .clicked()
            {
                self.translator.trigger_now();
            }
        });
    }

    fn render_calculator(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(RichText::new("EXPRESSION").monospace().size(10.0).color(TEXT_MUTED));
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

        ui.add_space(8.0);
        if let Some(err) = self.calc_error.clone() {
            Self::output_box(ui, &err, true);
        } else {
            Self::output_box(ui, &format!("= {}", self.calc_output), false);
        }

        ui.add_space(6.0);
        let copy_val = self.calc_output.clone();
        self.copy_button(ui, ctx, &copy_val, "result");
    }

    fn render_time_converter(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("BASE (HH:MM)").monospace().size(10.0).color(TEXT_MUTED));
            if ui
                .add(
                    egui::Button::new(RichText::new("Now").monospace().size(10.0).color(TEXT_PRIMARY))
                        .fill(BG_SURFACE)
                        .stroke(Stroke::new(1.0, BORDER_CRISP))
                        .rounding(Rounding::same(2.0)),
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

        ui.add_space(6.0);
        match time_converter::parse_base_time(&self.time_input) {
            Ok(base_utc) => {
                let rows = time_converter::convert_all_presets(base_utc);
                if self.time_input.trim().is_empty() {
                    ctx.request_repaint_after(Duration::from_secs(1));
                }
                for (label, formatted) in rows {
                    egui::Frame::none()
                        .fill(BG_SURFACE)
                        .stroke(Stroke::new(1.0, BORDER_CRISP))
                        .inner_margin(egui::Margin::symmetric(8.0, 5.0))
                        .rounding(Rounding::same(3.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{label:<4}"))
                                        .monospace()
                                        .strong()
                                        .size(11.0)
                                        .color(if label == "IST" { ACCENT_LIGHT } else { TEXT_MUTED }),
                                );
                                ui.label(
                                    RichText::new(&formatted)
                                        .monospace()
                                        .size(11.0)
                                        .color(TEXT_PRIMARY),
                                );
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("⧉").size(10.5).color(TEXT_MUTED),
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
                    ui.add_space(3.0);
                }
                let _ = Utc::now();
            }
            Err(err) => {
                Self::output_box(ui, &err, true);
            }
        }
    }

    fn render_unit_converter(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Category pills
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for &cat in UnitCategory::ALL {
                let active = self.unit_category == cat;
                let btn = egui::Button::new(
                    RichText::new(cat.label())
                        .monospace()
                        .size(10.5)
                        .color(if active { ACCENT_LIGHT } else { TEXT_MUTED }),
                )
                .fill(if active {
                    Color32::from_rgba_unmultiplied(255, 31, 31, 45)
                } else {
                    BG_SURFACE
                })
                .stroke(Stroke::new(1.0, if active { ACCENT } else { BORDER_CRISP }))
                .rounding(Rounding::same(2.0));
                if ui.add(btn).clicked() {
                    self.unit_category = cat;
                    self.unit_from = cat.units()[0].to_string();
                }
            }
        });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.unit_input)
                    .desired_width(ui.available_width() - 74.0)
                    .font(egui::TextStyle::Monospace),
            );
            let units = self.unit_category.units();
            egui::ComboBox::from_id_salt("unit_from_cb")
                .width(64.0)
                .selected_text(&self.unit_from)
                .show_ui(ui, |ui| {
                    for &u in units {
                        ui.selectable_value(&mut self.unit_from, u.to_string(), u);
                    }
                });
        });

        ui.add_space(6.0);
        match self.unit_input.trim().parse::<f64>() {
            Ok(val) => {
                for (u, converted) in
                    unit_converter::convert_all(self.unit_category, val, &self.unit_from)
                {
                    let formatted = format!("{} {u}", unit_converter::format_unit_val(converted));
                    egui::Frame::none()
                        .fill(BG_SURFACE)
                        .stroke(Stroke::new(1.0, BORDER_CRISP))
                        .inner_margin(egui::Margin::symmetric(8.0, 5.0))
                        .rounding(Rounding::same(3.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&formatted)
                                        .monospace()
                                        .size(11.5)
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
                                                RichText::new("⧉").size(10.5).color(TEXT_MUTED),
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
                    ui.add_space(3.0);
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

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let note = self.scratchpad_text.clone();
            self.copy_button(ui, ctx, &note, "note");
            if ui
                .add(
                    egui::Button::new(RichText::new("Clear").monospace().size(11.0).color(TEXT_MUTED))
                        .fill(BG_SURFACE)
                        .stroke(Stroke::new(1.0, BORDER_CRISP))
                        .rounding(Rounding::same(3.0)),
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
                    .desired_width(ui.available_width() - 52.0)
                    .font(egui::TextStyle::Monospace),
            );
            if ui
                .add(
                    egui::Button::new(RichText::new("Pin").monospace().size(11.0).color(Color32::WHITE))
                        .fill(ACCENT)
                        .rounding(Rounding::same(3.0)),
                )
                .clicked()
            {
                let text = self.clipboard.draft_pin.clone();
                self.clipboard.pin(&text);
                self.clipboard.draft_pin.clear();
            }
        });

        ui.add_space(6.0);
        ui.label(RichText::new("PINNED").monospace().size(10.0).color(ACCENT_LIGHT));
        if self.clipboard.pins.is_empty() {
            ui.label(RichText::new("No pinned snippets yet.").size(11.0).color(TEXT_MUTED));
        } else {
            let mut to_remove = None;
            for (i, pin) in self.clipboard.pins.clone().iter().enumerate() {
                egui::Frame::none()
                    .fill(Color32::from_rgba_unmultiplied(255, 31, 31, 18))
                    .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 31, 31, 70)))
                    .inner_margin(egui::Margin::symmetric(7.0, 4.0))
                    .rounding(Rounding::same(3.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let preview: String = pin.chars().take(28).collect();
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(preview)
                                            .monospace()
                                            .size(11.0)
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
                ui.add_space(2.0);
            }
            if let Some(idx) = to_remove {
                self.clipboard.unpin(idx);
            }
        }

        ui.add_space(6.0);
        ui.label(RichText::new("RECENT (LAST 10)").monospace().size(10.0).color(TEXT_MUTED));
        if self.clipboard.history.is_empty() {
            ui.label(
                RichText::new("Copy any tool result to populate history.")
                    .size(11.0)
                    .color(TEXT_MUTED),
            );
        } else {
            for item in self.clipboard.history.clone() {
                egui::Frame::none()
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0, BORDER_CRISP))
                    .inner_margin(egui::Margin::symmetric(7.0, 4.0))
                    .rounding(Rounding::same(3.0))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let preview: String = item.chars().take(26).collect();
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new(preview)
                                            .monospace()
                                            .size(11.0)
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
                                            RichText::new("Pin").monospace().size(9.5).color(ACCENT_LIGHT),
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
                ui.add_space(2.0);
            }
        }
    }

    fn render_text_utils(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let (words, chars) = text_utils::counts(&self.text_input);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("{words} words · {chars} chars"))
                    .monospace()
                    .size(10.0)
                    .color(TEXT_MUTED),
            );
        });

        ui.add(
            egui::TextEdit::multiline(&mut self.text_input)
                .hint_text("Paste or type text to transform...")
                .desired_rows(5)
                .desired_width(f32::INFINITY)
                .font(egui::TextStyle::Monospace),
        );

        ui.add_space(6.0);
        let buttons = [
            "UPPER", "lower", "Title Case", "Trim", "JSON Pretty", "JSON Min", "B64 Enc",
            "B64 Dec", "URL Enc", "URL Dec",
        ];
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            for label in buttons {
                let btn = egui::Button::new(
                    RichText::new(label).monospace().size(10.0).color(TEXT_PRIMARY),
                )
                .fill(BG_SURFACE)
                .stroke(Stroke::new(1.0, BORDER_CRISP))
                .rounding(Rounding::same(2.0));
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
            ui.add_space(6.0);
            Self::output_box(ui, &err, true);
        }

        ui.add_space(6.0);
        let text_copy = self.text_input.clone();
        self.copy_button(ui, ctx, &text_copy, "text");
    }

    fn render_extras(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        // Eyedropper Section
        ui.label(RichText::new("SCREEN EYEDROPPER").monospace().size(10.0).color(TEXT_MUTED));
        ui.horizontal(|ui| {
            let label = if self.sampling_color {
                "Click or Enter to Lock"
            } else {
                "Pick Pixel Color"
            };
            let btn = egui::Button::new(
                RichText::new(label)
                    .monospace()
                    .size(11.0)
                    .color(Color32::WHITE),
            )
            .fill(if self.sampling_color { ACCENT_LIGHT } else { ACCENT })
            .rounding(Rounding::same(3.0));
            if ui.add(btn).clicked() {
                self.sampling_color = !self.sampling_color;
            }
        });

        if let Some(c) = self.picked_color {
            ui.add_space(6.0);
            egui::Frame::none()
                .fill(BG_SURFACE)
                .stroke(Stroke::new(1.0, BORDER_CRISP))
                .inner_margin(egui::Margin::same(8.0))
                .rounding(Rounding::same(3.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (swatch, _) =
                            ui.allocate_exact_size(Vec2::new(32.0, 32.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            swatch,
                            Rounding::same(3.0),
                            Color32::from_rgb(c.r, c.g, c.b),
                        );
                        ui.painter()
                            .rect_stroke(swatch, Rounding::same(3.0), Stroke::new(1.0, BORDER_CRISP));
                        ui.vertical(|ui| {
                            let hex = c.hex();
                            let rgb = c.rgb_string();
                            ui.label(RichText::new(&hex).monospace().strong().color(TEXT_PRIMARY));
                            ui.label(RichText::new(&rgb).monospace().size(10.5).color(TEXT_MUTED));
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let hex = c.hex();
                        let rgb = c.rgb_string();
                        self.copy_button(ui, ctx, &hex, "HEX");
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Copy RGB")
                                        .monospace()
                                        .size(11.0)
                                        .color(TEXT_PRIMARY),
                                )
                                .fill(BG_DARK)
                                .stroke(Stroke::new(1.0, BORDER_CRISP))
                                .rounding(Rounding::same(3.0)),
                            )
                            .clicked()
                        {
                            self.copy_with_history(ctx, &rgb, "RGB");
                        }
                    });
                });
        }

        ui.add_space(12.0);
        ui.separator();
        ui.add_space(8.0);

        // Mini Focus Timer Section
        ui.label(RichText::new("FOCUS TIMER").monospace().size(10.0).color(TEXT_MUTED));
        ui.label(
            RichText::new(self.timer.formatted())
                .monospace()
                .strong()
                .size(26.0)
                .color(if self.timer.running {
                    ACCENT_LIGHT
                } else {
                    TEXT_PRIMARY
                }),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            for mins in [5u64, 15, 25] {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("{mins}m"))
                                .monospace()
                                .size(11.0)
                                .color(TEXT_PRIMARY),
                        )
                        .fill(BG_SURFACE)
                        .stroke(Stroke::new(1.0, BORDER_CRISP))
                        .rounding(Rounding::same(3.0)),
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
                            .size(11.0)
                            .color(Color32::WHITE),
                    )
                    .fill(ACCENT)
                    .rounding(Rounding::same(3.0)),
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
                            .size(11.0)
                            .color(TEXT_MUTED),
                    )
                    .fill(BG_SURFACE)
                    .stroke(Stroke::new(1.0, BORDER_CRISP))
                    .rounding(Rounding::same(3.0)),
                )
                .clicked()
            {
                self.timer.reset();
            }
        });
    }
}
