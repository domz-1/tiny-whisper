use eframe::egui;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const HF_BASE: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models";

const BG_BASE: egui::Color32 = egui::Color32::from_rgb(7, 10, 15);
const BG_PANEL: egui::Color32 = egui::Color32::from_rgb(11, 16, 25);
const BG_CARD: egui::Color32 = egui::Color32::from_rgb(15, 23, 38);
const BORDER: egui::Color32 = egui::Color32::from_rgb(30, 41, 59);
const CYAN: egui::Color32 = egui::Color32::from_rgb(0, 229, 255);
const TEAL: egui::Color32 = egui::Color32::from_rgb(20, 184, 166);
const TEXT_PRIMARY: egui::Color32 = egui::Color32::from_rgb(241, 245, 249);
const TEXT_MUTED: egui::Color32 = egui::Color32::from_rgb(148, 163, 184);

#[derive(Clone, Debug, Serialize, Deserialize)]
struct HistoryEntry {
    timestamp: String,
    lang: String,
    text: String,
}

#[derive(Clone, Debug)]
struct ModelSpec {
    code: &'static str,
    name: &'static str,
    file: &'static str,
    size_mb: &'static str,
}

const MODELS: &[ModelSpec] = &[
    ModelSpec { code: "ar", name: "Arabic", file: "ar.tzf", size_mb: "29.8 MB" },
    ModelSpec { code: "en", name: "English / ES / IT / PT", file: "en-es-it-pt.tzf", size_mb: "30.7 MB" },
    ModelSpec { code: "fr", name: "French / German", file: "fr-de.tzf", size_mb: "31.2 MB" },
    ModelSpec { code: "ru", name: "English / Russian / Ukrainian", file: "en-ru-uk.tzf", size_mb: "31.9 MB" },
    ModelSpec { code: "fa", name: "English / Persian", file: "en-fa.tzf", size_mb: "28.7 MB" },
    ModelSpec { code: "ja", name: "Japanese", file: "ja.tzf", size_mb: "32.0 MB" },
    ModelSpec { code: "ko", name: "Korean", file: "ko.tzf", size_mb: "31.5 MB" },
    ModelSpec { code: "hi", name: "Hindi / Marathi / Urdu", file: "hi-mr-ur.tzf", size_mb: "31.0 MB" },
    ModelSpec { code: "vad", name: "Silero VAD (Required)", file: "silero_vad.onnx", size_mb: "1.8 MB" },
];

#[derive(PartialEq, Eq)]
enum Tab {
    Dashboard,
    Languages,
    Hotkeys,
    History,
}

struct TinyWhisperApp {
    tab: Tab,
    model_dir: PathBuf,
    history_path: PathBuf,
    ar_hotkey: String,
    en_hotkey: String,
    active_lang: String,
    history_search: String,
    history: Vec<HistoryEntry>,
    status: String,
    is_recording: bool,
}

impl TinyWhisperApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BG_BASE;
        visuals.window_fill = BG_PANEL;
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(20, 30, 48);
        visuals.widgets.inactive.rounding = egui::Rounding::same(8.0);
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(30, 45, 68);
        visuals.widgets.hovered.rounding = egui::Rounding::same(8.0);
        visuals.widgets.active.bg_fill = egui::Color32::from_rgb(0, 180, 216);
        visuals.selection.bg_fill = egui::Color32::from_rgb(0, 180, 216);
        cc.egui_ctx.set_visuals(visuals);

        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let data_dir = PathBuf::from(&home).join(".local/share/tinyasr");
        let model_dir = data_dir.join("models");
        let history_path = data_dir.join("history.json");
        let history = fs::read_to_string(&history_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        Self {
            tab: Tab::Dashboard,
            model_dir,
            history_path,
            ar_hotkey: "Page_Down".into(),
            en_hotkey: "<Shift>Page_Down".into(),
            active_lang: "ar".into(),
            history_search: String::new(),
            history,
            status: "Ready — offline CPU mode".into(),
            is_recording: false,
        }
    }

    fn model_installed(&self, file: &str) -> bool {
        self.model_dir.join(file).exists()
    }

    fn download_model(&mut self, spec: &ModelSpec) {
        let _ = fs::create_dir_all(&self.model_dir);
        let gz_name = format!("{}.gz", spec.file);
        let gz_path = self.model_dir.join(&gz_name);
        let url = format!("{HF_BASE}/{gz_name}");
        let status = Command::new("sh")
            .arg("-c")
            .arg(format!("curl -fSL '{url}' -o '{}' && gunzip -f '{}'", gz_path.display(), gz_path.display()))
            .status();
        self.status = match status {
            Ok(s) if s.success() => format!("Downloaded {} ({})", spec.name, spec.file),
            _ => format!("Failed to download {}", spec.name),
        };
    }

    fn delete_model(&mut self, spec: &ModelSpec) {
        let p = self.model_dir.join(spec.file);
        if fs::remove_file(&p).is_ok() {
            self.status = format!("Deleted {}", spec.file);
        }
    }

    fn apply_hotkeys(&mut self) {
        let base = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings";
        let _ = Command::new("gsettings")
            .args([
                "set",
                &format!("org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:{base}/tinyasr-ar/"),
                "binding",
                &self.ar_hotkey,
            ])
            .status();
        let _ = Command::new("gsettings")
            .args([
                "set",
                &format!("org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:{base}/tinyasr-en/"),
                "binding",
                &self.en_hotkey,
            ])
            .status();
        self.status = format!("Applied hotkeys — AR: {} | EN: {}", self.ar_hotkey, self.en_hotkey);
    }

    fn card_frame() -> egui::Frame {
        egui::Frame::none()
            .fill(BG_CARD)
            .stroke(egui::Stroke::new(1.0, BORDER))
            .rounding(14.0)
            .inner_margin(18.0)
    }

    fn draw_logo(ui: &mut egui::Ui, size: f32) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, size * 0.24, BG_BASE);
        p.rect_stroke(rect, size * 0.24, egui::Stroke::new(1.5, TEAL));
        let heights = [0.24, 0.48, 0.76, 0.56, 0.84, 0.50, 0.26];
        let bar_w = size * 0.06;
        let gap = (size * 0.72 - bar_w * 7.0) / 6.0;
        let start_x = rect.left() + size * 0.14;
        let cy = rect.center().y;
        for (i, h) in heights.iter().enumerate() {
            let bh = size * 0.70 * h;
            let x = start_x + i as f32 * (bar_w + gap);
            let br = egui::Rect::from_min_max(egui::pos2(x, cy - bh / 2.0), egui::pos2(x + bar_w, cy + bh / 2.0));
            p.rect_filled(br, bar_w / 2.0, if i % 2 == 0 { CYAN } else { TEAL });
        }
    }

    fn draw_waveform(ui: &mut egui::Ui, active: bool) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(160.0, 42.0), egui::Sense::hover());
        let p = ui.painter();
        let t = ui.input(|i| i.time) as f32;
        let bars = 12;
        let bar_w = 6.0;
        let gap = (rect.width() - bars as f32 * bar_w) / (bars as f32 - 1.0);
        for i in 0..bars {
            let amp = if active {
                0.25 + 0.75 * ((t * 6.5 + i as f32 * 0.7).sin().abs())
            } else {
                0.18 + 0.14 * ((t * 1.6 + i as f32 * 0.55).sin().abs())
            };
            let bh = rect.height() * amp;
            let x = rect.left() + i as f32 * (bar_w + gap);
            let cy = rect.center().y;
            let br = egui::Rect::from_min_max(egui::pos2(x, cy - bh / 2.0), egui::pos2(x + bar_w, cy + bh / 2.0));
            let color = if active {
                if i % 2 == 0 { CYAN } else { TEAL }
            } else {
                egui::Color32::from_rgb(51, 65, 85)
            };
            p.rect_filled(br, 3.0, color);
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(if active { 40 } else { 120 }));
    }

    fn stat_card(ui: &mut egui::Ui, label: &str, value: &str, accent: egui::Color32) {
        Self::card_frame().inner_margin(14.0).show(ui, |ui| {
            ui.set_min_width(160.0);
            ui.label(egui::RichText::new(label).size(12.0).color(TEXT_MUTED));
            ui.add_space(4.0);
            ui.label(egui::RichText::new(value).size(22.0).strong().color(accent));
        });
    }
}

impl eframe::App for TinyWhisperApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::SidePanel::left("sidebar")
            .exact_width(216.0)
            .frame(egui::Frame::none().fill(BG_PANEL).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(16.0))
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    Self::draw_logo(ui, 40.0);
                    ui.add_space(4.0);
                    ui.vertical(|ui| {
                        ui.label(egui::RichText::new("Tiny Whisper").strong().size(17.0).color(TEXT_PRIMARY));
                        ui.label(egui::RichText::new("Offline AI Dictation").size(11.0).color(TEAL));
                    });
                });
                ui.add_space(22.0);

                for (tab, label) in [
                    (Tab::Dashboard, "Dashboard"),
                    (Tab::Languages, "Languages"),
                    (Tab::Hotkeys, "Hotkeys"),
                    (Tab::History, "History"),
                ] {
                    let selected = self.tab == tab;
                    let fill = if selected { egui::Color32::from_rgb(15, 38, 56) } else { egui::Color32::TRANSPARENT };
                    let stroke = if selected { egui::Stroke::new(1.0, TEAL) } else { egui::Stroke::NONE };
                    let resp = egui::Frame::none()
                        .fill(fill)
                        .stroke(stroke)
                        .rounding(10.0)
                        .inner_margin(egui::Margin::symmetric(12.0, 9.0))
                        .show(ui, |ui| {
                            ui.set_min_width(156.0);
                            ui.label(
                                egui::RichText::new(label)
                                    .size(14.0)
                                    .strong()
                                    .color(if selected { CYAN } else { TEXT_MUTED }),
                            );
                        })
                        .response
                        .interact(egui::Sense::click());
                    if resp.clicked() {
                        self.tab = tab;
                    }
                    ui.add_space(4.0);
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.label(egui::RichText::new("v0.1.0 • CPU Only").size(11.0).color(TEXT_MUTED));
                });
            });

        egui::TopBottomPanel::bottom("statusbar")
            .exact_height(30.0)
            .frame(egui::Frame::none().fill(BG_PANEL).stroke(egui::Stroke::new(1.0, BORDER)).inner_margin(egui::Margin::symmetric(16.0, 0.0)))
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let dot_color = if self.is_recording { CYAN } else { TEAL };
                    let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.0, dot_color);
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(&self.status).size(12.0).color(TEXT_MUTED));
                });
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG_BASE).inner_margin(24.0))
            .show(ctx, |ui| match self.tab {
                Tab::Dashboard => {
                    ui.heading(egui::RichText::new("Dashboard").size(26.0).strong().color(TEXT_PRIMARY));
                    ui.label(egui::RichText::new("Instant offline speech-to-text powered by Telegram TinyASR.").color(TEXT_MUTED));
                    ui.add_space(16.0);

                    Self::card_frame().show(ui, |ui| {
                        ui.horizontal(|ui| {
                            Self::draw_waveform(ui, self.is_recording);
                            ui.add_space(16.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    egui::RichText::new(if self.is_recording { "Listening..." } else { "Ready to dictate" })
                                        .size(20.0)
                                        .strong()
                                        .color(if self.is_recording { CYAN } else { TEXT_PRIMARY }),
                                );
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Active language: {}  •  Tap hotkey to toggle",
                                        if self.active_lang == "ar" { "Arabic (AR)" } else { "English (EN)" }
                                    ))
                                    .size(13.0)
                                    .color(TEXT_MUTED),
                                );
                            });
                        });
                        ui.add_space(16.0);
                        ui.horizontal(|ui| {
                            let btn_text = if self.is_recording { "Stop Recording" } else { "Start Dictation" };
                            let btn = egui::Button::new(
                                egui::RichText::new(btn_text).strong().color(BG_BASE),
                            )
                            .fill(if self.is_recording { egui::Color32::from_rgb(248, 113, 113) } else { CYAN })
                            .rounding(10.0)
                            .min_size(egui::vec2(150.0, 38.0));
                            if ui.add(btn).clicked() {
                                let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
                                let _ = Command::new(format!("{home}/.local/bin/tinyasr-dictate.sh"))
                                    .arg(&self.active_lang)
                                    .spawn();
                                self.is_recording = !self.is_recording;
                                self.status = if self.is_recording { "Listening...".into() } else { "Transcribing...".into() };
                            }
                            ui.add_space(10.0);
                            ui.selectable_value(&mut self.active_lang, "ar".into(), "Arabic (AR)");
                            ui.selectable_value(&mut self.active_lang, "en".into(), "English (EN)");
                        });
                    });

                    ui.add_space(16.0);
                    let installed = MODELS.iter().filter(|m| self.model_installed(m.file)).count();
                    ui.horizontal(|ui| {
                        Self::stat_card(ui, "Installed Models", &format!("{installed} / {}", MODELS.len()), TEAL);
                        ui.add_space(12.0);
                        Self::stat_card(ui, "Arabic Hotkey", &self.ar_hotkey, CYAN);
                        ui.add_space(12.0);
                        Self::stat_card(ui, "Engine", "CPU INT4", TEXT_PRIMARY);
                    });
                }
                Tab::Languages => {
                    ui.heading(egui::RichText::new("Languages").size(26.0).strong().color(TEXT_PRIMARY));
                    ui.label(egui::RichText::new("Download or remove quantized TinyASR models (~30 MB each).").color(TEXT_MUTED));
                    ui.add_space(14.0);
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for spec in MODELS {
                            let installed = self.model_installed(spec.file);
                            Self::card_frame().inner_margin(14.0).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| {
                                        ui.label(egui::RichText::new(spec.name).size(15.0).strong().color(TEXT_PRIMARY));
                                        ui.label(egui::RichText::new(format!("{}  •  {}", spec.file, spec.size_mb)).size(12.0).color(TEXT_MUTED));
                                    });
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if installed {
                                            if spec.code != "vad" && ui.button("Delete").clicked() {
                                                self.delete_model(spec);
                                            }
                                            ui.label(egui::RichText::new("Installed").strong().color(TEAL));
                                        } else if ui.button("Download").clicked() {
                                            self.download_model(spec);
                                        }
                                    });
                                });
                            });
                            ui.add_space(8.0);
                        }
                    });
                }
                Tab::Hotkeys => {
                    ui.heading(egui::RichText::new("Hotkeys").size(26.0).strong().color(TEXT_PRIMARY));
                    ui.label(egui::RichText::new("Customize global toggle shortcuts (GNOME format).").color(TEXT_MUTED));
                    ui.add_space(14.0);
                    Self::card_frame().show(ui, |ui| {
                        egui::Grid::new("hotkeys_grid").num_columns(2).spacing([20.0, 14.0]).show(ui, |ui| {
                            ui.label(egui::RichText::new("Arabic Dictation:").strong());
                            ui.text_edit_singleline(&mut self.ar_hotkey);
                            ui.end_row();
                            ui.label(egui::RichText::new("English Dictation:").strong());
                            ui.text_edit_singleline(&mut self.en_hotkey);
                            ui.end_row();
                        });
                        ui.add_space(14.0);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Quick presets (AR):").size(12.0).color(TEXT_MUTED));
                            for preset in ["Page_Down", "F9", "F10", "<Ctrl><Alt>v"] {
                                if ui.button(preset).clicked() {
                                    self.ar_hotkey = preset.into();
                                }
                            }
                        });
                        ui.add_space(14.0);
                        if ui.add(egui::Button::new(egui::RichText::new("Apply Hotkeys").strong().color(BG_BASE)).fill(CYAN).rounding(8.0)).clicked() {
                            self.apply_hotkeys();
                        }
                    });
                }
                Tab::History => {
                    ui.horizontal(|ui| {
                        ui.heading(egui::RichText::new("History").size(26.0).strong().color(TEXT_PRIMARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Clear All").clicked() {
                                self.history.clear();
                                let _ = fs::remove_file(&self.history_path);
                                self.status = "History cleared.".into();
                            }
                        });
                    });
                    ui.add_space(10.0);
                    ui.add(egui::TextEdit::singleline(&mut self.history_search).hint_text("Search transcriptions..."));
                    ui.add_space(12.0);
                    let q = self.history_search.to_lowercase();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        if self.history.is_empty() {
                            Self::card_frame().show(ui, |ui| {
                                ui.label(egui::RichText::new("No transcriptions recorded yet.").color(TEXT_MUTED));
                            });
                        }
                        for entry in self.history.iter().rev() {
                            if !q.is_empty() && !entry.text.to_lowercase().contains(&q) {
                                continue;
                            }
                            Self::card_frame().inner_margin(14.0).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(egui::RichText::new(format!("{}  •  {}", entry.lang.to_uppercase(), entry.timestamp)).size(11.0).color(TEAL));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.button("Copy").clicked() {
                                            ui.ctx().copy_text(entry.text.clone());
                                            self.status = "Copied to clipboard.".into();
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                                ui.label(egui::RichText::new(&entry.text).size(15.0).color(TEXT_PRIMARY));
                            });
                            ui.add_space(8.0);
                        }
                    });
                }
            });
    }
}

fn main() -> eframe::Result<()> {
    let pill_mode = std::env::args().any(|a| a == "--pill");
    let size = if pill_mode { [220.0, 56.0] } else { [880.0, 580.0] };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(size)
            .with_title("Tiny Whisper"),
        ..Default::default()
    };
    eframe::run_native(
        "Tiny Whisper",
        options,
        Box::new(|cc| Ok(Box::new(TinyWhisperApp::new(cc)))),
    )
}
