mod gui;
mod lampp;
mod services;
mod utils;

use std::env;
use std::process;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    if !utils::check_root() {
        let current_exe = env::current_exe()?;
        let args: Vec<String> = env::args().skip(1).collect();

        let status = process::Command::new("sudo")
            .arg("-E")
            .arg(current_exe)
            .args(args)
            .status();

        match status {
            Ok(s) if s.success() => return Ok(()),
            _ => {
                eprintln!("Aplikasi ini memerlukan hak akses root/sudo.");
                process::exit(1);
            }
        }
    }

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([850.0, 650.0])
            .with_title("XAMPP Control Panel for Arch Linux"),
        ..Default::default()
    };

    eframe::run_native(
        "LAMPP Manager",
        native_options,
        Box::new(|cc| Ok(Box::new(gui::LamppApp::new(cc)))),
    )
    .map_err(|e| anyhow::anyhow!("GUI error: {}", e))?;

    Ok(())
}
