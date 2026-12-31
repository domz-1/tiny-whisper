use eframe::egui;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

const HF_BASE: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models";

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
        visuals.panel_fill = egui::Color32::from_rgb(11, 15, 20);
        visuals.window_fill = egui::Color32::from_rgb(17, 24, 39);
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(22, 31, 46);
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(30, 41, 59);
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
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        let script = format!("{home}/.local/bin/tinyasr-dictate.sh");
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
        self.status = format!("Applied hotkeys: AR={} | EN={} ({script})", self.ar_hotkey, self.en_hotkey);
    }

    fn draw_logo(ui: &mut egui::Ui, size: f32) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(rect, size * 0.22, egui::Color32::from_rgb(15, 23, 42));
        p.rect_stroke(rect, size * 0.22, egui::Stroke::new(1.5, egui::Color32::from_rgb(20, 184, 166)));
        let heights = [0.22, 0.45, 0.72, 0.56, 0.82, 0.48, 0.24];
        let bar_w = size * 0.06;
        let gap = (size * 0.74 - bar_w * 7.0) / 6.0;
        let start_x = rect.left() + size * 0.13;
        let cy = rect.center().y;
        for (i, h) in heights.iter().enumerate() {
            let bh = size * 0.72 * h;
            let x = start_x + i as f32 * (bar_w + gap);
            let br = egui::Rect::from_min_max(egui::pos2(x, cy - bh / 2.0), egui::pos2(x + bar_w, cy + bh / 2.0));
            let color = if i % 2 == 0 {
                egui::Color32::from_rgb(0, 229, 255)
            } else {
                egui::Color32::from_rgb(20, 184, 166)
            };
            p.rect_filled(br, bar_w / 2.0, color);
        }
    }
}

impl eframe::App for TinyWhisperApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let cyan = egui::Color32::from_rgb(0, 229, 255);
        let teal = egui::Color32::from_rgb(20, 184, 166);
        let muted = egui::Color32::from_rgb(148, 163, 184);

        egui::SidePanel::left("sidebar").exact_width(200.0).show(ctx, |ui| {
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                Self::draw_logo(ui, 38.0);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new("Tiny Whisper").strong().size(17.0).color(egui::Color32::WHITE));
                    ui.label(egui::RichText::new("Offline AI Dictation").size(11.0).color(teal));
                });
            });
            ui.add_space(18.0);
            ui.separator();
            ui.add_space(10.0);

            for (tab, label) in [
                (Tab::Dashboard, "Dashboard"),
                (Tab::Languages, "Languages"),
                (Tab::Hotkeys, "Hotkeys"),
                (Tab::History, "History"),
            ] {
                let selected = self.tab == tab;
                let btn = egui::SelectableLabel::new(
                    selected,
                    egui::RichText::new(label).size(14.0).color(if selected { cyan } else { egui::Color32::WHITE }),
                );
                if ui.add_sized([180.0, 34.0], btn).clicked() {
                    self.tab = tab;
                }
            }
        });

        egui::TopBottomPanel::bottom("statusbar").exact_height(28.0).show(ctx, |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(egui::RichText::new(&self.status).size(12.0).color(muted));
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(12.0);
            match self.tab {
                Tab::Dashboard => {
                    ui.heading(egui::RichText::new("Dashboard").color(egui::Color32::WHITE));
                    ui.add_space(8.0);
                    egui::Frame::none()
                        .fill(egui::Color32::from_rgb(17, 24, 39))
                        .rounding(12.0)
                        .inner_margin(16.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                Self::draw_logo(ui, 44.0);
                                ui.add_space(10.0);
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(if self.is_recording { "Listening..." } else { "Ready to dictate" }).strong().size(16.0).color(if self.is_recording { cyan } else { egui::Color32::WHITE }));
                                    ui.label(egui::RichText::new(format!("Arabic hotkey: {}  |  English hotkey: {}", self.ar_hotkey, self.en_hotkey)).size(12.0).color(muted));
                                });
                            });
                            ui.add_space(14.0);
                            if ui.button(if self.is_recording { "Stop Recording" } else { "Toggle Dictation (AR)" }).clicked() {
                                let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
                                let _ = Command::new(format!("{home}/.local/bin/tinyasr-dictate.sh"))
                                    .arg(&self.active_lang)
                                    .spawn();
                                self.is_recording = !self.is_recording;
                                self.status = if self.is_recording { "Listening...".into() } else { "Transcribing...".into() };
                            }
                        });
                    ui.add_space(12.0);
                    let installed = MODELS.iter().filter(|m| self.model_installed(m.file)).count();
                    ui.label(egui::RichText::new(format!("Installed models: {installed} / {}", MODELS.len())).color(teal));
                }
                Tab::Languages => {
                    ui.heading(egui::RichText::new("Language Model Manager").color(egui::Color32::WHITE));
                    ui.label(egui::RichText::new("Download or remove TinyASR quantized INT4 models (~30 MB each).").color(muted));
                    ui.add_space(10.0);
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for spec in MODELS {
                            let installed = self.model_installed(spec.file);
                            egui::Frame::none()
                                .fill(egui::Color32::from_rgb(17, 24, 39))
                                .rounding(8.0)
                                .inner_margin(10.0)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.vertical(|ui| {
                                            ui.label(egui::RichText::new(spec.name).strong().color(egui::Color32::WHITE));
                                            ui.label(egui::RichText::new(format!("{}  •  {}", spec.file, spec.size_mb)).size(11.0).color(muted));
                                        });
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if installed {
                                                if spec.code != "vad" && ui.button("Delete").clicked() {
                                                    self.delete_model(spec);
                                                }
                                                ui.label(egui::RichText::new("Installed").color(teal));
                                            } else if ui.button("Download").clicked() {
                                                self.download_model(spec);
                                            }
                                        });
                                    });
                                });
                            ui.add_space(6.0);
                        }
                    });
                }
                Tab::Hotkeys => {
                    ui.heading(egui::RichText::new("Hotkey Settings").color(egui::Color32::WHITE));
                    ui.label(egui::RichText::new("Customize global toggle keys (GNOME format, e.g. Page_Down, F9, <Ctrl><Alt>v).").color(muted));
                    ui.add_space(12.0);
                    egui::Grid::new("hotkeys_grid").num_columns(2).spacing([16.0, 12.0]).show(ui, |ui| {
                        ui.label("Arabic Dictation:");
                        ui.text_edit_singleline(&mut self.ar_hotkey);
                        ui.end_row();

                        ui.label("English Dictation:");
                        ui.text_edit_singleline(&mut self.en_hotkey);
                        ui.end_row();
                    });
                    ui.add_space(14.0);
                    if ui.button("Apply Hotkeys").clicked() {
                        self.apply_hotkeys();
                    }
                }
                Tab::History => {
                    ui.horizontal(|ui| {
                        ui.heading(egui::RichText::new("Transcription History").color(egui::Color32::WHITE));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Clear").clicked() {
                                self.history.clear();
                                let _ = fs::remove_file(&self.history_path);
                                self.status = "History cleared.".into();
                            }
                        });
                    });
                    ui.add_space(8.0);
                    ui.text_edit_singleline(&mut self.history_search);
                    ui.add_space(8.0);
                    let q = self.history_search.to_lowercase();
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        if self.history.is_empty() {
                            ui.label(egui::RichText::new("No transcriptions recorded yet.").color(muted));
                        }
                        for entry in self.history.iter().rev() {
                            if !q.is_empty() && !entry.text.to_lowercase().contains(&q) {
                                continue;
                            }
                            egui::Frame::none()
                                .fill(egui::Color32::from_rgb(17, 24, 39))
                                .rounding(8.0)
                                .inner_margin(10.0)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new(format!("{} • {}", entry.lang.to_uppercase(), entry.timestamp)).size(11.0).color(teal));
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if ui.button("Copy").clicked() {
                                                ui.ctx().copy_text(entry.text.clone());
                                                self.status = "Copied to clipboard.".into();
                                            }
                                        });
                                    });
                                    ui.label(&entry.text);
                                });
                            ui.add_space(6.0);
                        }
                    });
                }
            }
        });
    }
}

fn main() -> eframe::Result<()> {
    let pill_mode = std::env::args().any(|a| a == "--pill");
    let size = if pill_mode { [220.0, 56.0] } else { [820.0, 540.0] };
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
