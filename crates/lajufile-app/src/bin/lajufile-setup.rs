#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};

use egui::{Align, Color32, CornerRadius, FontId, Layout, Margin, RichText, Stroke, Vec2};
use lajufile_app::installer::{
    InstallOptions, build_payload_file, build_setup_executable, default_install_dir,
    launch_installed_path, perform_install, perform_uninstall,
};

const LICENSE_TEXT: &str = include_str!("../../../../LICENSE");

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    License,
    Options,
    Done,
}

struct SetupApp {
    uninstall_mode: bool,
    step: Step,
    accepted: bool,
    install_dir: String,
    desktop_shortcut: bool,
    start_menu_shortcut: bool,
    launch_after: bool,
    error: Option<String>,
    pending_job: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
}

impl SetupApp {
    fn new(uninstall_mode: bool, install_dir: PathBuf) -> Self {
        Self {
            uninstall_mode,
            step: Step::License,
            accepted: false,
            install_dir: install_dir.display().to_string(),
            desktop_shortcut: true,
            start_menu_shortcut: true,
            launch_after: true,
            error: None,
            pending_job: None,
        }
    }

    fn poll_pending_job(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.pending_job else {
            return;
        };
        match rx.try_recv() {
            Ok(Ok(())) => {
                self.pending_job = None;
                self.error = None;
                self.step = Step::Done;
            }
            Ok(Err(err)) => {
                self.pending_job = None;
                self.error = Some(err);
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.pending_job = None;
                self.error = Some("Background installer task terminated unexpectedly".to_string());
            }
        }
    }
}

impl eframe::App for SetupApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_pending_job(&ctx);
        let bg = Color32::from_rgb(0x0D, 0x11, 0x17);
        let card = Color32::from_rgb(0x16, 0x1B, 0x24);
        let border = Color32::from_rgb(0x28, 0x32, 0x42);
        let accent = Color32::from_rgb(0x3B, 0x82, 0xF6);
        let text = Color32::from_rgb(0xEB, 0xF0, 0xF7);
        let muted = Color32::from_rgb(0x94, 0xA3, 0xB8);

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(bg).inner_margin(Margin::same(22)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("LajuFile Setup")
                            .size(21.0)
                            .strong()
                            .color(text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                                .size(12.0)
                                .color(accent),
                        );
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new(if self.uninstall_mode {
                        "Uninstall LajuFile Download Manager from this computer."
                    } else {
                        "High-speed multi-connection download manager & browser capture suite."
                    })
                    .size(12.0)
                    .color(muted),
                );
                ui.add_space(14.0);

                egui::Frame::new()
                    .fill(card)
                    .stroke(Stroke::new(1.0, border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(16))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        if self.uninstall_mode {
                            self.draw_uninstall_body(ui, text, muted);
                        } else {
                            match self.step {
                                Step::License => self.draw_license(ui, text, muted),
                                Step::Options => self.draw_options(ui, text, muted),
                                Step::Done => self.draw_done(ui, text, muted),
                            }
                        }
                    });

                if let Some(err) = &self.error {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(err)
                            .size(11.5)
                            .color(Color32::from_rgb(0xF8, 0x71, 0x71)),
                    );
                }

                ui.with_layout(Layout::bottom_up(Align::RIGHT), |ui| {
                    ui.horizontal(|ui| {
                        if self.uninstall_mode {
                            self.draw_uninstall_buttons(ui, &ctx, accent);
                        } else {
                            self.draw_install_buttons(ui, &ctx, accent);
                        }
                    });
                });
            });
    }
}

impl SetupApp {
    fn draw_license(&mut self, ui: &mut egui::Ui, text: Color32, muted: Color32) {
        ui.label(
            RichText::new("License & Terms and Conditions")
                .size(13.5)
                .strong()
                .color(text),
        );
        ui.add_space(6.0);
        egui::ScrollArea::vertical()
            .max_height(210.0)
            .show(ui, |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(LICENSE_TEXT)
                            .font(FontId::monospace(10.5))
                            .color(muted),
                    )
                    .wrap(),
                );
            });
        ui.add_space(10.0);
        ui.checkbox(
            &mut self.accepted,
            "I accept the MIT License and Terms and Conditions",
        );
    }

    fn draw_options(&mut self, ui: &mut egui::Ui, text: Color32, muted: Color32) {
        ui.label(
            RichText::new("Installation Folder & Shortcuts")
                .size(13.5)
                .strong()
                .color(text),
        );
        ui.add_space(8.0);
        ui.label(RichText::new("Destination folder:").size(11.5).color(muted));
        ui.add_space(4.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.install_dir)
                .desired_width(f32::INFINITY)
                .margin(Vec2::new(10.0, 8.0)),
        );
        ui.add_space(12.0);
        let app_menu_label = if cfg!(windows) {
            "Create Start Menu shortcut"
        } else {
            "Create Applications Launcher entry"
        };
        ui.checkbox(&mut self.start_menu_shortcut, app_menu_label);
        ui.checkbox(&mut self.desktop_shortcut, "Create Desktop shortcut");
        ui.checkbox(
            &mut self.launch_after,
            "Launch LajuFile after setup finishes",
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new("Includes LajuFile Desktop, Chrome/Edge/Brave/Vivaldi/Opera/Firefox Extension package, and built-in uninstaller.")
                .size(11.0)
                .color(muted),
        );
    }

    fn draw_done(&self, ui: &mut egui::Ui, text: Color32, muted: Color32) {
        ui.label(
            RichText::new("LajuFile has been installed successfully!")
                .size(15.0)
                .strong()
                .color(Color32::from_rgb(0x34, 0xD3, 0x99)),
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new(format!("Installed to: {}", self.install_dir))
                .size(11.5)
                .color(text),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new("Browser extension files are located inside the extension subfolder and can also be paired directly from inside LajuFile.")
                .size(11.0)
                .color(muted),
        );
    }

    fn draw_uninstall_body(&self, ui: &mut egui::Ui, text: Color32, muted: Color32) {
        if self.step == Step::Done {
            ui.label(
                RichText::new("LajuFile has been uninstalled.")
                    .size(14.5)
                    .strong()
                    .color(text),
            );
            return;
        }
        ui.label(
            RichText::new(format!("Remove LajuFile from:\n{}", self.install_dir))
                .size(12.5)
                .color(text),
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new("Desktop/Start Menu shortcuts and Windows Uninstall entries will be removed. Your downloaded files remain untouched.")
                .size(11.0)
                .color(muted),
        );
    }

    fn draw_install_buttons(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, accent: Color32) {
        match self.step {
            Step::License => {
                if ui.button("Cancel").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                ui.add_space(8.0);
                if ui
                    .add_enabled(self.accepted, egui::Button::new("Next ->").fill(accent))
                    .clicked()
                {
                    self.step = Step::Options;
                }
            }
            Step::Options => {
                let busy = self.pending_job.is_some();
                if busy {
                    ui.spinner();
                    ui.label("Installing...");
                    ui.add_space(8.0);
                }
                if ui.add_enabled(!busy, egui::Button::new("Cancel")).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                ui.add_space(6.0);
                if ui
                    .add_enabled(!busy, egui::Button::new("<- Back"))
                    .clicked()
                {
                    self.step = Step::License;
                }
                ui.add_space(8.0);
                if ui
                    .add_enabled(!busy, egui::Button::new("Install").fill(accent))
                    .clicked()
                {
                    self.error = None;
                    let options = InstallOptions {
                        install_dir: PathBuf::from(self.install_dir.trim()),
                        desktop_shortcut: self.desktop_shortcut,
                        start_menu_shortcut: self.start_menu_shortcut,
                    };
                    let (tx, rx) = std::sync::mpsc::channel();
                    let repaint_ctx = ctx.clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(perform_install(&options));
                        repaint_ctx.request_repaint();
                    });
                    self.pending_job = Some(rx);
                    ctx.request_repaint();
                }
            }
            Step::Done => {
                if ui.add(egui::Button::new("Finish").fill(accent)).clicked() {
                    if self.launch_after {
                        launch_installed_app(Path::new(self.install_dir.trim()));
                    }
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn draw_uninstall_buttons(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, accent: Color32) {
        if self.step == Step::Done {
            if ui.add(egui::Button::new("Close").fill(accent)).clicked() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        let busy = self.pending_job.is_some();
        if busy {
            ui.spinner();
            ui.label("Uninstalling...");
            ui.add_space(8.0);
        }
        if ui.add_enabled(!busy, egui::Button::new("Cancel")).clicked() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ui.add_space(8.0);
        if ui
            .add_enabled(
                !busy,
                egui::Button::new("Uninstall").fill(Color32::from_rgb(0xDC, 0x26, 0x26)),
            )
            .clicked()
        {
            self.error = None;
            let target = PathBuf::from(self.install_dir.trim());
            let (tx, rx) = std::sync::mpsc::channel();
            let repaint_ctx = ctx.clone();
            std::thread::spawn(move || {
                let _ = tx.send(perform_uninstall(&target));
                repaint_ctx.request_repaint();
            });
            self.pending_job = Some(rx);
            ctx.request_repaint();
        }
    }
}

fn parse_arg_value(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|pair| pair[0] == flag)
        .map(|pair| pair[1].clone())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--pack") {
        let payload_only = args.iter().any(|a| a == "--payload-only");
        let stub = parse_arg_value(&args, "--stub");
        if !payload_only && stub.is_none() {
            eprintln!("missing --stub");
            return ExitCode::from(2);
        }
        let Some(app_exe) = parse_arg_value(&args, "--app") else {
            eprintln!("missing --app");
            return ExitCode::from(2);
        };
        let Some(ext_dir) = parse_arg_value(&args, "--ext") else {
            eprintln!("missing --ext");
            return ExitCode::from(2);
        };
        let Some(license) = parse_arg_value(&args, "--license") else {
            eprintln!("missing --license");
            return ExitCode::from(2);
        };
        let Some(readme) = parse_arg_value(&args, "--readme") else {
            eprintln!("missing --readme");
            return ExitCode::from(2);
        };
        let Some(out_exe) = parse_arg_value(&args, "--out") else {
            eprintln!("missing --out");
            return ExitCode::from(2);
        };
        let res = if payload_only {
            build_payload_file(
                &PathBuf::from(app_exe),
                &PathBuf::from(ext_dir),
                &PathBuf::from(license),
                &PathBuf::from(readme),
                &PathBuf::from(out_exe),
            )
        } else {
            build_setup_executable(
                &PathBuf::from(stub.unwrap()),
                &PathBuf::from(app_exe),
                &PathBuf::from(ext_dir),
                &PathBuf::from(license),
                &PathBuf::from(readme),
                &PathBuf::from(out_exe),
            )
        };
        return match res {
            Ok(count) => {
                println!("Packed {count} files into installer.");
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("Pack failed: {err}");
                ExitCode::FAILURE
            }
        };
    }

    let invoked_as_uninstaller = std::env::current_exe()
        .ok()
        .and_then(|p| {
            p.file_stem()
                .map(|s| s.to_string_lossy().eq_ignore_ascii_case("uninstall"))
        })
        .unwrap_or(false);
    let uninstall_mode = invoked_as_uninstaller || args.iter().any(|a| a == "--uninstall");
    let silent = args.iter().any(|a| a == "--silent");
    let relaunch = args.iter().any(|a| a == "--relaunch");
    let install_dir = parse_arg_value(&args, "--dir")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            if uninstall_mode
                && let Ok(exe) = std::env::current_exe()
                && let Some(dir) = infer_uninstall_dir(&exe)
            {
                return dir;
            }
            default_install_dir()
        });

    if silent {
        if relaunch {
            std::thread::sleep(std::time::Duration::from_millis(350));
        }
        let result = if uninstall_mode {
            perform_uninstall(&install_dir)
        } else {
            perform_install(&InstallOptions {
                install_dir: install_dir.clone(),
                desktop_shortcut: !relaunch,
                start_menu_shortcut: true,
            })
        };
        return match result {
            Ok(()) => {
                if relaunch && !uninstall_mode {
                    launch_installed_app(&install_dir);
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("{err}");
                ExitCode::FAILURE
            }
        };
    }

    let icon =
        eframe::icon_data::from_png_bytes(include_bytes!("../../../../assets/icons/icon-32.png"))
            .ok();
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([560.0, 440.0])
        .with_resizable(false);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let title = if uninstall_mode {
        "LajuFile Uninstall"
    } else {
        "LajuFile Setup"
    };
    if eframe::run_native(
        title,
        options,
        Box::new(move |_cc| Ok(Box::new(SetupApp::new(uninstall_mode, install_dir)))),
    )
    .is_err()
    {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn launch_installed_app(install_dir: &Path) {
    let exe = launch_installed_path(install_dir);
    let mut cmd = std::process::Command::new(exe);
    if install_dir.is_dir() {
        cmd.current_dir(install_dir);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let _ = cmd.spawn();
}

fn infer_uninstall_dir(exe: &Path) -> Option<PathBuf> {
    let parent = exe.parent()?;
    if parent.file_name().and_then(|n| n.to_str()) == Some("MacOS")
        && let Some(contents) = parent.parent()
        && contents.file_name().and_then(|n| n.to_str()) == Some("Contents")
        && let Some(bundle) = contents.parent()
    {
        return Some(bundle.to_path_buf());
    }
    Some(parent.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infer_uninstall_dir_resolves_macos_app_bundle_root() {
        assert_eq!(
            infer_uninstall_dir(Path::new(
                "/Applications/LajuFile.app/Contents/MacOS/uninstall"
            )),
            Some(PathBuf::from("/Applications/LajuFile.app"))
        );
        assert_eq!(
            infer_uninstall_dir(Path::new("/opt/lajufile/uninstall")),
            Some(PathBuf::from("/opt/lajufile"))
        );
    }
}
