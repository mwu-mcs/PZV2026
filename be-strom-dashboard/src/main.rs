use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use be_strom_mqtt_sub::{Config, DeviceData, Event, Qty, Subscriber};
use eframe::egui::{self, Align, Align2, Color32, CornerRadius, FontFamily, FontId, Layout, RichText, Stroke};

// ── Scale maxima for progress bars ───────────────────────────────────────────
const MAX_CURRENT_A: f64 = 16.0;
const MAX_POWER_W: f64 = 7_500.0;

// ── Colour palette (shared with the Qt dashboard) ────────────────────────────
const COL_BG: Color32 = Color32::from_rgb(18, 22, 36);
const COL_CARD: Color32 = Color32::from_rgb(28, 33, 50);
const COL_CARD_BORDER: Color32 = Color32::from_rgb(55, 62, 88);
const COL_TRACK: Color32 = Color32::from_rgb(38, 44, 66);
const COL_TEXT: Color32 = Color32::from_rgb(221, 227, 245);
const COL_LABEL: Color32 = Color32::from_rgb(140, 150, 180);
const COL_DIM: Color32 = Color32::from_rgb(80, 90, 120);
const COL_ACCENT_BLUE: Color32 = Color32::from_rgb(90, 190, 255);

const COL_GOOD: Color32 = Color32::from_rgb(50, 210, 120);
const COL_WARN: Color32 = Color32::from_rgb(255, 185, 50);
const COL_CRIT: Color32 = Color32::from_rgb(230, 60, 60);
const COL_CONNECTED: Color32 = Color32::from_rgb(50, 210, 120);
const COL_DISCONNECTED: Color32 = Color32::from_rgb(200, 60, 60);

/// Font family used for emphasised text (Segoe UI Semibold if available).
const BOLD: &str = "bold";

// ─────────────────────────────────────────────────────────────────────────────

#[derive(Default)]
struct AppState {
    data: Option<DeviceData>,
    connected: bool,
    last_update: Option<Instant>,
    last_error: Option<String>,
    host: String,
    port: u16,
    topic: String,
}

struct DashboardApp {
    state: Arc<Mutex<AppState>>,
}

impl DashboardApp {
    fn new(cc: &eframe::CreationContext<'_>, state: Arc<Mutex<AppState>>) -> Self {
        install_fonts(&cc.egui_ctx);

        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = COL_BG;
        visuals.window_fill = COL_BG;
        visuals.override_text_color = Some(COL_TEXT);
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, COL_CARD_BORDER);
        // Always dark, independent of the OS theme; apply to both theme slots.
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.all_styles_mut(|style| style.visuals = visuals.clone());

        Self { state }
    }
}

/// Use Segoe UI (like Qt on Windows) with egui's built-in fonts as fallback
/// for emoji and missing glyphs. Falls back silently on other systems.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let fallback = fonts.families[&FontFamily::Proportional].clone();

    let mut load = |name: &str, file: &str| -> bool {
        match std::fs::read(format!(r"C:\Windows\Fonts\{file}")) {
            Ok(bytes) => {
                fonts
                    .font_data
                    .insert(name.to_owned(), Arc::new(egui::FontData::from_owned(bytes)));
                true
            }
            Err(_) => false,
        }
    };
    let regular = load("segoe-ui", "segoeui.ttf");
    let bold = load("segoe-ui-semibold", "seguisb.ttf");

    let mut proportional = fallback.clone();
    if regular {
        proportional.insert(0, "segoe-ui".to_owned());
    }
    let mut bold_family = proportional.clone();
    if bold {
        bold_family.insert(0, "segoe-ui-semibold".to_owned());
    }
    fonts.families.insert(FontFamily::Proportional, proportional);
    fonts.families.insert(FontFamily::Name(BOLD.into()), bold_family);
    ctx.set_fonts(fonts);
}

// ── Helpers ───────────────────────────────────────────────────────────────────

fn bold(text: impl Into<String>) -> RichText {
    RichText::new(text).family(FontFamily::Name(BOLD.into()))
}

/// Interpolate a load fraction → green / amber / red.
fn load_color(fraction: f32) -> Color32 {
    if fraction < 0.5 {
        COL_GOOD
    } else if fraction < 0.8 {
        COL_WARN
    } else {
        COL_CRIT
    }
}

fn fraction_of(value: f64, max: f64) -> f32 {
    (value / max).clamp(0.0, 1.0) as f32
}

fn card_frame() -> egui::Frame {
    egui::Frame::default()
        .fill(COL_CARD)
        .corner_radius(CornerRadius::same(10))
        .stroke(Stroke::new(1.0, COL_CARD_BORDER))
}

/// Slim rounded bar on a dark track, optionally with centred text.
fn bar(ui: &mut egui::Ui, width: f32, height: f32, fraction: f32, color: Color32, text: Option<&str>) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter();
    let radius = CornerRadius::same(4);
    painter.rect_filled(rect, radius, COL_TRACK);
    if fraction > 0.0 {
        let mut fill = rect;
        fill.set_width((rect.width() * fraction).max(height.min(rect.width())));
        painter.rect_filled(fill, radius, color);
    }
    if let Some(text) = text {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(10.5),
            COL_TEXT,
        );
    }
}

/// A single labelled row: label | value right-aligned, then a progress bar.
fn metric_row(ui: &mut egui::Ui, icon: &str, label: &str, qty: &Qty, max: f64) {
    let fraction = fraction_of(qty.value, max);
    let color = load_color(fraction);

    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{icon} {label}")).color(COL_LABEL).size(12.5));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(bold(format!("{:.2} {}", qty.value, qty.unit)).color(color).size(14.5));
        });
    });
    bar(ui, ui.available_width(), 10.0, fraction, color, None);
    ui.add_space(8.0);
}

/// Draw one phase card inside the provided `Ui`.
fn phase_card(ui: &mut egui::Ui, title: &str, current: &Qty, power: &Qty) {
    card_frame()
        .inner_margin(egui::Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());

            ui.horizontal(|ui| {
                ui.label(RichText::new("⚡").size(16.0));
                ui.label(bold(title).size(16.0).color(COL_ACCENT_BLUE));
            });
            ui.add(egui::Separator::default().spacing(14.0));

            metric_row(ui, "〜", "Current", current, MAX_CURRENT_A);
            metric_row(ui, "⚡", "Power", power, MAX_POWER_W);
        });
}

/// Full-width info card: icon + label on the left, big value on the right.
fn info_card(ui: &mut egui::Ui, icon: &str, label: &str, value: &str, value_color: Color32) {
    card_frame()
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(icon).size(20.0));
                ui.add_space(4.0);
                ui.label(RichText::new(label).size(14.5).color(COL_LABEL));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(bold(value).size(24.0).color(value_color));
                });
            });
        });
}

// ── eframe App ────────────────────────────────────────────────────────────────

impl eframe::App for DashboardApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Refresh every 500 ms so the "last update" timer stays accurate.
        ui.ctx().request_repaint_after(Duration::from_millis(500));

        let state = self.state.lock().unwrap();

        // ── Header (bottom border only) ───────────────────────────────────────
        let header = egui::Panel::top("header")
            .frame(
                egui::Frame::default()
                    .fill(COL_CARD)
                    .inner_margin(egui::Margin::symmetric(16, 12)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(bold("⚡  BE-Strom Dashboard").size(20.0).color(COL_ACCENT_BLUE));

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (dot_color, status_text) = if state.connected {
                            (COL_CONNECTED, "● Connected")
                        } else {
                            (COL_DISCONNECTED, "● Disconnected")
                        };
                        ui.label(bold(status_text).color(dot_color).size(13.0));
                        ui.add_space(12.0);

                        if let Some(instant) = state.last_update {
                            let secs = instant.elapsed().as_secs();
                            let ts = if secs == 0 {
                                "Updated just now".to_owned()
                            } else {
                                format!("Updated {secs}s ago")
                            };
                            ui.label(RichText::new(ts).color(COL_LABEL).size(12.0));
                            ui.add_space(8.0);
                        }

                        if let Some(data) = &state.data
                            && !data.device.is_empty()
                        {
                            ui.label(
                                RichText::new(format!("🖥  {}", data.device))
                                    .color(COL_LABEL)
                                    .size(12.5),
                            );
                        }
                    });
                });
            });
        let r = header.response.rect;
        ui.painter()
            .hline(r.x_range(), r.bottom(), Stroke::new(1.0, COL_CARD_BORDER));

        // ── Central panel ──────────────────────────────────────────────────────
        egui::CentralPanel::default()
            .frame(
                egui::Frame::default()
                    .fill(COL_BG)
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;

                let Some(data) = &state.data else {
                    waiting_page(ui, &state);
                    return;
                };

                // ── Voltage ───────────────────────────────────────────────────
                let v_text = format!("{:.1} {}", data.voltage.value, data.voltage.unit);
                info_card(ui, "🔌", "Mains Voltage", &v_text, COL_ACCENT_BLUE);
                ui.add_space(14.0);

                // ── Three phase cards in equal columns ────────────────────────
                let phases = [
                    ("Phase 1", &data.current_1, &data.power_1),
                    ("Phase 2", &data.current_2, &data.power_2),
                    ("Phase 3", &data.current_3, &data.power_3),
                ];
                ui.columns(3, |cols| {
                    for (col, (title, current, power)) in cols.iter_mut().zip(phases.iter()) {
                        phase_card(col, title, current, power);
                    }
                });
                ui.add_space(14.0);

                // ── Total power ───────────────────────────────────────────────
                let powers = [data.power_1.value, data.power_2.value, data.power_3.value];
                let total_w: f64 = powers.iter().sum();
                let total_text = format!("{total_w:.2} {}", data.power_1.unit);
                let total_color = load_color(fraction_of(total_w, MAX_POWER_W * 3.0));
                info_card(ui, "⚡", "Total Power (all phases)", &total_text, total_color);
                ui.add_space(14.0);

                // ── Load balance ──────────────────────────────────────────────
                ui.horizontal(|ui| {
                    let spacing = 10.0;
                    ui.spacing_mut().item_spacing.x = spacing;
                    let width = (ui.available_width() - spacing * 2.0) / 3.0;
                    let denom = total_w.max(1.0);
                    for (i, p) in powers.iter().enumerate() {
                        let share = (p / denom) as f32;
                        let text = format!("L{} {:.0}%", i + 1, share * 100.0);
                        let color = load_color(fraction_of(*p, MAX_POWER_W));
                        bar(ui, width, 18.0, share, color, Some(&text));
                    }
                });
                ui.add_space(4.0);
                ui.label(RichText::new("Load balance across phases").color(COL_LABEL).size(11.0));
            });
    }
}

/// Shown until the first message arrives.
fn waiting_page(ui: &mut egui::Ui, state: &AppState) {
    ui.vertical_centered(|ui| {
        ui.add_space((ui.available_height() / 2.0 - 40.0).max(0.0));

        let (title, detail) = if state.connected {
            ("⏳  Waiting for data…", format!("Subscribed to '{}'", state.topic))
        } else {
            ("🔌  Connecting to MQTT broker…", format!("{}:{}", state.host, state.port))
        };
        ui.label(RichText::new(title).size(17.0).color(COL_LABEL));
        ui.add_space(4.0);
        ui.label(RichText::new(detail).size(13.0).color(COL_DIM));

        if let Some(err) = &state.last_error {
            ui.add_space(4.0);
            ui.label(RichText::new(format!("⚠  {err}")).size(12.0).color(COL_WARN));
        }
    });
}

// ── MQTT subscriber ───────────────────────────────────────────────────────────

fn start_mqtt(state: Arc<Mutex<AppState>>) -> std::io::Result<Subscriber> {
    let config = {
        let s = state.lock().unwrap();
        Config {
            host: s.host.clone(),
            port: s.port,
            topic: s.topic.clone(),
            client_id: "be-strom-dashboard".into(),
            ..Default::default()
        }
    };
    let (host, port) = (config.host.clone(), config.port);

    Subscriber::start(config, move |event| {
        let mut s = state.lock().unwrap();
        match event {
            Event::Connected => {
                println!("[mqtt] connected to {host}:{port}");
                s.connected = true;
                s.last_error = None;
            }
            Event::Data(data) => {
                s.data = Some(data);
                s.last_update = Some(Instant::now());
            }
            Event::Disconnected { error } => {
                eprintln!("[mqtt] disconnected ({error}) — retrying…");
                s.connected = false;
                s.last_error = Some(error);
            }
            Event::Error(error) => eprintln!("[mqtt] {error}"),
        }
    })
}

// ── Entry point ───────────────────────────────────────────────────────────────

fn main() -> eframe::Result<()> {
    let host = std::env::var("MQTT_HOST").unwrap_or_else(|_| "localhost".to_string());
    let port: u16 = std::env::var("MQTT_PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(1883);
    let topic = std::env::var("MQTT_TOPIC").unwrap_or_else(|_| "be-strom/data".to_string());

    let app_state = AppState {
        host,
        port,
        topic,
        ..Default::default()
    };
    let state: Arc<Mutex<AppState>> = Arc::new(Mutex::new(app_state));

    let _mqtt = start_mqtt(Arc::clone(&state)).expect("failed to start mqtt subscriber");

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("BE-Strom Dashboard")
            .with_inner_size([780.0, 480.0])
            .with_min_inner_size([640.0, 400.0]),
        ..Default::default()
    };

    eframe::run_native(
        "BE-Strom Dashboard",
        native_options,
        Box::new(|cc| Ok(Box::new(DashboardApp::new(cc, Arc::clone(&state))))),
    )
}
