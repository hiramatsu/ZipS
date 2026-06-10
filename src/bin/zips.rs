use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

use anyhow::{Context as _, Result};
use eframe::egui;
use zips::{create_zip, human_size, CreateOptions, CreateSummary};

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([460.0, 560.0])
            .with_min_inner_size([380.0, 420.0])
            .with_title("ZipS")
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../../assets/icon-512.png"))
                    .expect("assets/icon-512.png の読み込みに失敗"),
            ),
        ..Default::default()
    };
    eframe::run_native(
        "ZipS",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Settings {
    /// trueなら固定の出力先、falseならドロップ元と同じディレクトリ
    use_fixed_dest: bool,
    fixed_dest: Option<PathBuf>,
    /// 圧縮レベル (0-9, 0=無圧縮)
    level: u8,
    /// .DS_Storeなどのシステムファイルを除外する
    exclude_system: bool,
    /// 同名のZipがある場合に自動リネームする (falseなら上書き)
    auto_rename: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            use_fixed_dest: false,
            fixed_dest: None,
            level: 6,
            exclude_system: true,
            auto_rename: true,
        }
    }
}

enum Msg {
    Log(String),
    Done {
        output: PathBuf,
        summary: CreateSummary,
    },
    Error(String),
}

struct App {
    settings: Settings,
    show_settings: bool,
    busy: bool,
    log: Vec<String>,
    last_output: Option<PathBuf>,
    rx: Option<Receiver<Msg>>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_japanese_fonts(&cc.egui_ctx);
        let settings = cc
            .storage
            .and_then(|s| eframe::get_value(s, eframe::APP_KEY))
            .unwrap_or_default();
        Self {
            settings,
            show_settings: false,
            busy: false,
            log: Vec::new(),
            last_output: None,
            rx: None,
        }
    }

    fn start_job(&mut self, paths: Vec<PathBuf>, ctx: egui::Context) {
        if self.busy {
            self.log.push("⚠ 処理中です。完了までお待ちください".into());
            return;
        }
        self.busy = true;
        self.last_output = None;
        self.log.push(format!("--- {}件のアイテムを圧縮 ---", paths.len()));
        let settings = self.settings.clone();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        thread::spawn(move || {
            let result = run_job(&paths, &settings, &tx, &ctx);
            let msg = match result {
                Ok((output, summary)) => Msg::Done { output, summary },
                Err(e) => Msg::Error(format!("{e:#}")),
            };
            tx.send(msg).ok();
            ctx.request_repaint();
        });
    }

    fn poll_messages(&mut self) {
        let Some(rx) = &self.rx else { return };
        let mut done = false;
        for msg in rx.try_iter() {
            match msg {
                Msg::Log(line) => self.log.push(line),
                Msg::Done { output, summary } => {
                    self.log.push(format!(
                        "✅ 完了: {} ({}ファイル, {} -> {})",
                        output.display(),
                        summary.files,
                        human_size(summary.total_bytes),
                        human_size(summary.archive_bytes),
                    ));
                    self.last_output = Some(output);
                    done = true;
                }
                Msg::Error(e) => {
                    self.log.push(format!("❌ エラー: {e}"));
                    done = true;
                }
            }
        }
        if done {
            self.busy = false;
            self.rx = None;
        }
        // ログが増えすぎたら古いものから捨てる
        if self.log.len() > 500 {
            let cut = self.log.len() - 500;
            self.log.drain(..cut);
        }
    }
}

fn run_job(
    paths: &[PathBuf],
    settings: &Settings,
    tx: &Sender<Msg>,
    ctx: &egui::Context,
) -> Result<(PathBuf, CreateSummary)> {
    let first = paths.first().context("ドロップされたパスがありません")?;
    let dest_dir = if settings.use_fixed_dest {
        settings
            .fixed_dest
            .clone()
            .context("出力先フォルダが設定されていません (設定画面で選択してください)")?
    } else {
        first
            .parent()
            .context("親ディレクトリを取得できません")?
            .to_path_buf()
    };
    let base_name = if paths.len() == 1 {
        first
            .file_name()
            .context("ファイル名を取得できません")?
            .to_string_lossy()
            .into_owned()
    } else {
        "アーカイブ".to_string()
    };

    let mut output = dest_dir.join(format!("{base_name}.zip"));
    if output.symlink_metadata().is_ok() {
        if settings.auto_rename {
            output = unique_path(&dest_dir, &base_name);
        } else {
            std::fs::remove_file(&output)
                .with_context(|| format!("{} を上書きできません", output.display()))?;
        }
    }

    let opts = CreateOptions {
        level: settings.level,
        include_system: !settings.exclude_system,
    };
    let summary = create_zip(&output, paths, &opts, &mut |line| {
        tx.send(Msg::Log(line)).ok();
        ctx.request_repaint();
    })?;
    Ok((output, summary))
}

/// "name.zip" が存在するなら "name 2.zip", "name 3.zip", ... を返す
fn unique_path(dir: &std::path::Path, base_name: &str) -> PathBuf {
    for n in 2.. {
        let candidate = dir.join(format!("{base_name} {n}.zip"));
        if candidate.symlink_metadata().is_err() {
            return candidate;
        }
    }
    unreachable!()
}

impl eframe::App for App {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        eframe::set_value(storage, eframe::APP_KEY, &self.settings);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_messages();

        // ドラッグ&ドロップの処理
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect()
        });
        if !dropped.is_empty() {
            self.start_job(dropped, ctx.clone());
        }

        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.heading("ZipS");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("⚙ 設定").clicked() {
                        self.show_settings = !self.show_settings;
                    }
                });
            });
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(8.0);

            // ドロップゾーン
            let fill = if hovering {
                ui.visuals().selection.bg_fill.gamma_multiply(0.3)
            } else {
                ui.visuals().faint_bg_color
            };
            let stroke = if hovering {
                egui::Stroke::new(2.0, ui.visuals().selection.stroke.color)
            } else {
                egui::Stroke::new(1.5, ui.visuals().widgets.inactive.bg_stroke.color)
            };
            egui::Frame::default()
                .fill(fill)
                .stroke(stroke)
                .corner_radius(12.0)
                .inner_margin(16.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.set_height(150.0);
                    ui.vertical_centered(|ui| {
                        if self.busy {
                            ui.add_space(46.0);
                            ui.spinner();
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new("圧縮中…").size(16.0));
                        } else if hovering {
                            ui.add_space(58.0);
                            ui.label(egui::RichText::new("ここにドロップ!").size(20.0).strong());
                        } else {
                            ui.add_space(26.0);
                            ui.label(egui::RichText::new("📦").size(40.0));
                            ui.add_space(8.0);
                            ui.label(
                                egui::RichText::new(
                                    "ファイルやフォルダをここにドロップしてZip圧縮",
                                )
                                .size(16.0),
                            );
                        }
                    });
                });

            ui.add_space(6.0);

            // 出力先の表示
            let dest_text = if self.settings.use_fixed_dest {
                match &self.settings.fixed_dest {
                    Some(p) => format!("出力先: {}", p.display()),
                    None => "出力先: 未設定 (設定画面で選択してください)".to_string(),
                }
            } else {
                "出力先: 元のファイルと同じディレクトリ".to_string()
            };
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(dest_text).weak());
            });

            if let Some(output) = self.last_output.clone() {
                if ui.button("🔍 Finderで表示").clicked() {
                    Command::new("open").arg("-R").arg(&output).spawn().ok();
                }
            }

            ui.add_space(6.0);
            ui.separator();

            // ログ表示
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for line in &self.log {
                        ui.label(egui::RichText::new(line).size(12.0));
                    }
                });
        });

        // 設定ウィンドウ
        let Self {
            show_settings,
            settings,
            ..
        } = self;
        egui::Window::new("設定")
            .open(show_settings)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(egui::RichText::new("出力先").strong());
                ui.radio_value(
                    &mut settings.use_fixed_dest,
                    false,
                    "元のファイルと同じディレクトリ (デフォルト)",
                );
                ui.horizontal(|ui| {
                    ui.radio_value(&mut settings.use_fixed_dest, true, "固定フォルダ:");
                    if ui.button("選択…").clicked() {
                        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                            settings.fixed_dest = Some(dir);
                            settings.use_fixed_dest = true;
                        }
                    }
                });
                if let Some(p) = &settings.fixed_dest {
                    ui.label(egui::RichText::new(format!("　{}", p.display())).weak());
                }

                ui.separator();
                ui.label(egui::RichText::new("圧縮").strong());
                ui.add(
                    egui::Slider::new(&mut settings.level, 0..=9).text("圧縮レベル (0=無圧縮)"),
                );
                ui.checkbox(
                    &mut settings.exclude_system,
                    ".DS_Storeなどのシステムファイルを除外",
                );

                ui.separator();
                ui.label(egui::RichText::new("同名のZipがある場合").strong());
                ui.radio_value(&mut settings.auto_rename, true, "自動でリネーム (名前 2.zip)");
                ui.radio_value(&mut settings.auto_rename, false, "上書きする");
            });
    }
}

/// 日本語表示のため、システムのヒラギノフォントを読み込む
fn setup_japanese_fonts(ctx: &egui::Context) {
    const CANDIDATES: &[&str] = &[
        "/System/Library/Fonts/ヒラギノ角ゴシック W4.ttc",
        "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/Library/Fonts/Osaka.ttf",
    ];
    for path in CANDIDATES {
        if let Ok(data) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts
                .font_data
                .insert("japanese".into(), egui::FontData::from_owned(data).into());
            // 英数字と日本語でフォントが混ざるとベースラインがズレるため、
            // Proportionalでは先頭に挿入して全文字をヒラギノで描画する
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, "japanese".into());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push("japanese".into());
            ctx.set_fonts(fonts);
            return;
        }
    }
    eprintln!("警告: 日本語フォントが見つかりませんでした");
}
