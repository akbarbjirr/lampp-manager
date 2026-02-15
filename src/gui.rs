use crate::lampp::{LamppManager, ServiceStatus};
use eframe::egui;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use tokio::runtime::Runtime;

#[derive(Debug, PartialEq)]
enum ActiveTab {
    Services,
    Projects,
    System,
}

enum Command {
    StartAll,
    StopAll,
    RestartAll,
    StartService(String),
    StopService(String),
    RestartService(String),
    RefreshStatus,
    ConfigureApachePort(String),
    ConfigurePhpMemory(String),
    ConfigureMariaDBPassword(String),
    CheckDependencies,
    // New Commands
    ListProjects,
    CreateProject(String),
    CheckPHPVersion,
    RepairMariaDB,
}

enum Event {
    Log(String),
    StatusUpdate(Vec<ServiceStatus>),
    ProjectList(Vec<String>),
    PHPVersion(String),
    SystemStatus(Vec<(String, String, bool)>),
}

pub struct LamppApp {
    // Logic
    logs: Arc<Mutex<Vec<String>>>,
    statuses: Vec<ServiceStatus>,
    projects: Vec<String>,
    php_version: String,
    command_tx: Sender<Command>,
    event_rx: Receiver<Event>,

    // UI State
    active_tab: ActiveTab,
    config_open: bool,
    config_service: String,
    input_value: String,
    new_project_name: String,
    system_status: Vec<(String, String, bool)>,
}

impl LamppApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let (command_tx, command_rx) = std::sync::mpsc::channel();
        let (event_tx, event_rx) = std::sync::mpsc::channel();
        let logs = Arc::new(Mutex::new(Vec::new()));

        let manager = Arc::new(LamppManager::new().expect("Failed to initialize LamppManager"));
        let manager_clone = manager.clone();
        let event_tx_clone = event_tx.clone();

        // Background worker thread
        std::thread::spawn(move || {
            let rt = Runtime::new().unwrap();
            rt.block_on(async {
                while let Ok(cmd) = command_rx.recv() {
                    let should_refresh = !matches!(
                        &cmd,
                        Command::CheckDependencies
                            | Command::ListProjects
                            | Command::CheckPHPVersion
                    );

                    match cmd {
                        Command::StartAll => {
                            let _ = manager_clone.start_all().await;
                            event_tx_clone
                                .send(Event::Log("Starting all services...".to_string()))
                                .ok();
                        }
                        Command::StopAll => {
                            let _ = manager_clone.stop_all().await;
                            event_tx_clone
                                .send(Event::Log("Stopping all services...".to_string()))
                                .ok();
                        }
                        Command::RestartAll => {
                            let _ = manager_clone.restart_all().await;
                            event_tx_clone
                                .send(Event::Log("Restarting all services...".to_string()))
                                .ok();
                        }
                        Command::StartService(name) => {
                            match manager_clone.start_service(&name).await {
                                Ok(_) => {
                                    event_tx_clone
                                        .send(Event::Log(format!("Started {}", name)))
                                        .ok();
                                    // Refresh status immediately
                                    if let Ok(st) = manager_clone.get_all_status().await {
                                        event_tx_clone.send(Event::StatusUpdate(st)).ok();
                                    }
                                }
                                Err(e) => {
                                    event_tx_clone
                                        .send(Event::Log(format!("Error starting {}: {}", name, e)))
                                        .ok();
                                }
                            }
                        }
                        Command::StopService(name) => {
                            match manager_clone.stop_service(&name).await {
                                Ok(_) => {
                                    event_tx_clone
                                        .send(Event::Log(format!("Stopped {}", name)))
                                        .ok();
                                    if let Ok(st) = manager_clone.get_all_status().await {
                                        event_tx_clone.send(Event::StatusUpdate(st)).ok();
                                    }
                                }
                                Err(e) => {
                                    event_tx_clone
                                        .send(Event::Log(format!("Error stopping {}: {}", name, e)))
                                        .ok();
                                }
                            }
                        }
                        Command::RestartService(name) => {
                            match manager_clone.restart_service(&name).await {
                                Ok(_) => {
                                    event_tx_clone
                                        .send(Event::Log(format!("Restarted {}", name)))
                                        .ok();
                                    if let Ok(st) = manager_clone.get_all_status().await {
                                        event_tx_clone.send(Event::StatusUpdate(st)).ok();
                                    }
                                }
                                Err(e) => {
                                    event_tx_clone
                                        .send(Event::Log(format!(
                                            "Error restarting {}: {}",
                                            name, e
                                        )))
                                        .ok();
                                }
                            }
                        }
                        Command::ConfigureApachePort(port) => {
                            if let Err(e) = crate::utils::set_apache_port(&port).await {
                                event_tx_clone
                                    .send(Event::Log(format!("Error configuring Apache: {}", e)))
                                    .ok();
                            } else {
                                event_tx_clone
                                    .send(Event::Log(format!("Apache port set to {}", port)))
                                    .ok();
                            }
                        }
                        Command::ConfigurePhpMemory(limit) => {
                            if let Err(e) = crate::utils::set_php_memory(&limit).await {
                                event_tx_clone
                                    .send(Event::Log(format!("Error configuring PHP: {}", e)))
                                    .ok();
                            } else {
                                event_tx_clone
                                    .send(Event::Log(format!("PHP memory limit set to {}", limit)))
                                    .ok();
                            }
                        }
                        Command::ConfigureMariaDBPassword(pass) => {
                            if let Err(e) = crate::utils::set_mariadb_root_password(&pass).await {
                                event_tx_clone
                                    .send(Event::Log(format!("Error configuring MariaDB: {}", e)))
                                    .ok();
                            } else {
                                event_tx_clone
                                    .send(Event::Log("MariaDB password updated".to_string()))
                                    .ok();
                            }
                        }
                        Command::CheckDependencies => {
                            let dependencies = vec![
                                ("Apache Server", "httpd"),
                                ("MariaDB Database", "mariadb"),
                                ("PHP Interpreter", "php"),
                                ("phpMyAdmin", "phpmyadmin"),
                                ("OpenSSL", "openssl"),
                            ];
                            let mut results = Vec::new();
                            
                            event_tx_clone
                                .send(Event::Log("Checking system dependencies...".to_string()))
                                .ok();

                            for (name, pkg) in dependencies {
                                let installed = match crate::utils::check_package_installed(pkg).await {
                                    Ok(b) => b,
                                    Err(_) => false,
                                };
                                results.push((name.to_string(), pkg.to_string(), installed));
                            }
                            event_tx_clone.send(Event::SystemStatus(results)).ok();
                            event_tx_clone.send(Event::Log("System check complete.".to_string())).ok();
                        }
                        Command::RefreshStatus => {
                            if let Ok(st) = manager_clone.get_all_status().await {
                                event_tx_clone.send(Event::StatusUpdate(st)).ok();
                            }
                        }
                        Command::ListProjects => match crate::utils::list_projects().await {
                            Ok(list) => {
                                event_tx_clone.send(Event::ProjectList(list)).ok();
                            }
                            Err(e) => {
                                event_tx_clone
                                    .send(Event::Log(format!("Error listing projects: {}", e)))
                                    .ok();
                            }
                        },
                        Command::CreateProject(name) => {
                            match crate::utils::create_project(&name).await {
                                Ok(_) => {
                                    event_tx_clone
                                        .send(Event::Log(format!("Project '{}' created", name)))
                                        .ok();
                                    // Refresh list
                                    if let Ok(list) = crate::utils::list_projects().await {
                                        event_tx_clone.send(Event::ProjectList(list)).ok();
                                    }
                                }
                                Err(e) => {
                                    event_tx_clone
                                        .send(Event::Log(format!("Error creating project: {}", e)))
                                        .ok();
                                }
                            }
                        }
                        Command::CheckPHPVersion => {
                            if let Ok(v) = crate::utils::get_php_version().await {
                                event_tx_clone.send(Event::PHPVersion(v)).ok();
                            }
                        }
                        Command::RepairMariaDB => {
                            event_tx_clone
                                .send(Event::Log("Attempting to repair MariaDB...".to_string()))
                                .ok();
                            match crate::utils::repair_mariadb().await {
                                Ok(_) => {
                                    event_tx_clone
                                        .send(Event::Log(
                                            "Repair commands executed. Try starting MySQL now."
                                                .to_string(),
                                        ))
                                        .ok();
                                }
                                Err(e) => {
                                    event_tx_clone
                                        .send(Event::Log(format!("Error repairing MariaDB: {}", e)))
                                        .ok();
                                }
                            }
                        }
                    }

                    if should_refresh {
                        if let Ok(st) = manager_clone.get_all_status().await {
                            event_tx_clone.send(Event::StatusUpdate(st)).ok();
                        }
                    }
                }
            });
        });

        // Initial actions
        command_tx.send(Command::CheckDependencies).ok();
        command_tx.send(Command::RefreshStatus).ok();
        command_tx.send(Command::ListProjects).ok();
        command_tx.send(Command::CheckPHPVersion).ok();

        // Apply custom style
        configure_custom_style(&_cc.egui_ctx);

        Self {
            logs,
            statuses: Vec::new(),
            projects: Vec::new(),
            php_version: "Unknown".to_string(),
            command_tx,
            event_rx,
            active_tab: ActiveTab::Services,
            config_open: false,
            config_service: String::new(),
            input_value: String::new(),
            new_project_name: String::new(),
            system_status: Vec::new(),
        }
    }
}

fn configure_custom_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();

    // Spacing and sizes - More generous spacing
    style.spacing.item_spacing = egui::vec2(12.0, 12.0);
    style.spacing.window_margin = egui::Margin::same(16.0);
    style.spacing.button_padding = egui::vec2(16.0, 10.0);
    style.spacing.indent = 20.0;

    // Visuals - Smoother rounded corners
    style.visuals.widgets.noninteractive.rounding = egui::Rounding::same(10.0);
    style.visuals.widgets.inactive.rounding = egui::Rounding::same(10.0);
    style.visuals.widgets.hovered.rounding = egui::Rounding::same(10.0);
    style.visuals.widgets.active.rounding = egui::Rounding::same(10.0);
    style.visuals.widgets.open.rounding = egui::Rounding::same(10.0);
    style.visuals.window_rounding = egui::Rounding::same(16.0);

    // Premium Dark Theme - Rich Slate Blue Palette
    style.visuals.window_fill = egui::Color32::from_rgb(11, 15, 25);      // Deep Navy
    style.visuals.panel_fill = egui::Color32::from_rgb(15, 23, 42);       // Slate 900
    
    // Widget colors with better contrast
    style.visuals.widgets.noninteractive.fg_stroke =
        egui::Stroke::new(1.0, egui::Color32::from_rgb(226, 232, 240));   // Slate 200
    style.visuals.widgets.inactive.weak_bg_fill = egui::Color32::from_rgb(30, 41, 59);     // Slate 800
    style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(51, 65, 85));
    style.visuals.widgets.hovered.weak_bg_fill = egui::Color32::from_rgb(51, 65, 85);      // Slate 700
    style.visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.5, egui::Color32::from_rgb(100, 116, 139));
    style.visuals.widgets.active.weak_bg_fill = egui::Color32::from_rgb(71, 85, 105);      // Slate 600
    style.visuals.widgets.active.bg_stroke = egui::Stroke::new(2.0, egui::Color32::from_rgb(148, 163, 184));
    
    // Selection and highlights
    style.visuals.selection.bg_fill = egui::Color32::from_rgb(59, 130, 246);  // Blue 500
    style.visuals.selection.stroke = egui::Stroke::new(1.0, egui::Color32::from_rgb(96, 165, 250));
    
    // Extreme contrast mode for better readability
    style.visuals.extreme_bg_color = egui::Color32::from_rgb(8, 10, 18);
    
    ctx.set_style(style);
}

impl eframe::App for LamppApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Receive events
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                Event::Log(msg) => {
                    self.logs.lock().unwrap().push(msg);
                }
                Event::StatusUpdate(st) => {
                    self.statuses = st;
                }
                Event::ProjectList(list) => {
                    self.projects = list;
                }
                Event::PHPVersion(v) => {
                    self.php_version = v;
                }
                Event::SystemStatus(status) => {
                    self.system_status = status;
                }
            }
        }

        let panel_frame = egui::Frame::central_panel(&ctx.style())
            .inner_margin(20.0)
            .fill(egui::Color32::from_rgb(8, 12, 20)); // Very Dark Background

        egui::CentralPanel::default()
            .frame(panel_frame)
            .show(ctx, |ui| {
                // Premium Header Section with gradient-like effect
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(15, 23, 42))
                    .inner_margin(egui::Margin::symmetric(20.0, 16.0))
                    .rounding(12.0)
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(59, 130, 246).linear_multiply(0.3)))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                // Title with gradient-like colors
                                ui.horizontal(|ui| {
                                    ui.label(
                                        egui::RichText::new("🚀")
                                            .size(32.0),
                                    );
                                    ui.label(
                                        egui::RichText::new("LAMPP")
                                            .size(32.0)
                                            .color(egui::Color32::from_rgb(96, 165, 250)) // Blue 400
                                            .strong(),
                                    );
                                    ui.label(
                                        egui::RichText::new("Manager")
                                            .size(32.0)
                                            .color(egui::Color32::from_rgb(147, 197, 253)) // Blue 300
                                            .strong(),
                                    );
                                });
                                ui.add_space(4.0);
                                ui.label(
                                    egui::RichText::new("Control Panel for Linux")
                                        .italics()
                                        .size(13.0)
                                        .color(egui::Color32::from_rgb(148, 163, 184)), // Slate 400
                                );
                            });

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let quit_btn = egui::Button::new(
                                    egui::RichText::new("✕ Quit")
                                        .size(14.0)
                                        .color(egui::Color32::from_rgb(248, 113, 113)) // Red 400
                                )
                                .fill(egui::Color32::from_rgb(127, 29, 29).linear_multiply(0.5))
                                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(239, 68, 68)))
                                .rounding(8.0);
                                
                                if ui.add(quit_btn).clicked() {
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                            });
                        });
                    });

                ui.add_space(20.0);

                // Premium Tab Navigation
                ui.horizontal(|ui| {
                    ui.style_mut().spacing.item_spacing.x = 12.0;

                    let tab_btn =
                        |ui: &mut egui::Ui, label: &str, tab: ActiveTab, current: &ActiveTab| {
                            let selected = *current == tab;
                            let text = egui::RichText::new(label)
                                .size(15.0)
                                .color(if selected {
                                    egui::Color32::from_rgb(224, 242, 254) // Blue 100
                                } else {
                                    egui::Color32::from_rgb(148, 163, 184) // Slate 400
                                })
                                .strong();

                            let button = egui::Button::new(text)
                                .fill(if selected {
                                    egui::Color32::from_rgb(59, 130, 246) // Blue 500
                                } else {
                                    egui::Color32::from_rgb(30, 41, 59) // Slate 800
                                })
                                .stroke(if selected {
                                    egui::Stroke::new(1.5, egui::Color32::from_rgb(96, 165, 250)) // Blue 400
                                } else {
                                    egui::Stroke::new(1.0, egui::Color32::from_rgb(51, 65, 85)) // Slate 700
                                })
                                .rounding(10.0);

                            let response = ui.add(button);
                            if response.clicked() {
                                return Some(tab);
                            }
                            None
                        };

                    if let Some(tab) =
                        tab_btn(ui, "🔌 Services", ActiveTab::Services, &self.active_tab)
                    {
                        self.active_tab = tab;
                    }
                    if let Some(tab) =
                        tab_btn(ui, "📂 Projects", ActiveTab::Projects, &self.active_tab)
                    {
                        self.active_tab = tab;
                    }
                    if let Some(tab) = tab_btn(ui, "💻 System", ActiveTab::System, &self.active_tab)
                    {
                        self.active_tab = tab;
                    }
                });

                ui.add_space(20.0);

                // Premium Content Area with subtle glow
                let content_frame = egui::Frame::group(&ctx.style())
                    .fill(egui::Color32::from_rgb(15, 23, 42)) // Slate 900
                    .inner_margin(20.0)
                    .rounding(12.0)
                    .stroke(egui::Stroke::new(1.5, egui::Color32::from_rgb(51, 65, 85))); // Slate 700

                content_frame.show(ui, |ui| {
                    match self.active_tab {
                        ActiveTab::Services => {
                            // Premium Global Actions Toolbar
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("⚡ Global Controls")
                                        .strong()
                                        .size(15.0)
                                        .color(egui::Color32::from_rgb(203, 213, 225)), // Slate 300
                                );
                                
                                ui.add_space(10.0);

                                // Start All Button
                                let start_btn = egui::Button::new(
                                    egui::RichText::new("▶ Start All")
                                        .color(egui::Color32::from_rgb(134, 239, 172)) // Green 300
                                )
                                .fill(egui::Color32::from_rgb(22, 101, 52).linear_multiply(0.6))
                                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(34, 197, 94)))
                                .rounding(8.0);
                                
                                if ui.add(start_btn).clicked() {
                                    self.command_tx.send(Command::StartAll).ok();
                                }
                                
                                // Stop All Button
                                let stop_btn = egui::Button::new(
                                    egui::RichText::new("⏹ Stop All")
                                        .color(egui::Color32::from_rgb(252, 165, 165)) // Red 300
                                )
                                .fill(egui::Color32::from_rgb(127, 29, 29).linear_multiply(0.6))
                                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(239, 68, 68)))
                                .rounding(8.0);
                                
                                if ui.add(stop_btn).clicked() {
                                    self.command_tx.send(Command::StopAll).ok();
                                }
                                
                                // Restart All Button
                                let restart_btn = egui::Button::new(
                                    egui::RichText::new("🔄 Restart All")
                                        .color(egui::Color32::from_rgb(165, 180, 252)) // Indigo 300
                                )
                                .fill(egui::Color32::from_rgb(55, 48, 163).linear_multiply(0.6))
                                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(99, 102, 241)))
                                .rounding(8.0);
                                
                                if ui.add(restart_btn).clicked() {
                                    self.command_tx.send(Command::RestartAll).ok();
                                }

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let refresh_btn = egui::Button::new(
                                            egui::RichText::new("🔄 Refresh Status")
                                                .color(egui::Color32::from_rgb(186, 230, 253)) // Sky 200
                                        )
                                        .fill(egui::Color32::from_rgb(7, 89, 133).linear_multiply(0.6))
                                        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(14, 165, 233)))
                                        .rounding(8.0);
                                        
                                        if ui.add(refresh_btn).clicked() {
                                            self.command_tx.send(Command::RefreshStatus).ok();
                                        }
                                    },
                                );
                            });

                            ui.add_space(18.0);
                            ui.separator();
                            ui.add_space(18.0);

                            // Premium Services Table
                            egui::Grid::new("services_grid")
                                .num_columns(5)
                                .spacing([45.0, 18.0])
                                .striped(true)
                                .show(ui, |ui| {
                                    // Premium Headers
                                    let header_fmt = |text: &str| {
                                        egui::RichText::new(text)
                                            .strong()
                                            .size(14.0)
                                            .color(egui::Color32::from_rgb(147, 197, 253)) // Blue 300
                                    };
                                    ui.label(header_fmt("📦 Module"));
                                    ui.label(header_fmt("🔢 PID"));
                                    ui.label(header_fmt("🔌 Port"));
                                    ui.label(header_fmt("📊 Status"));
                                    ui.label(header_fmt("⚙️ Actions"));
                                    ui.end_row();

                                    for status in &self.statuses {
                                        // Module Name with icon
                                        ui.label(
                                            egui::RichText::new(&status.name)
                                                .size(14.0)
                                                .strong()
                                                .color(egui::Color32::from_rgb(226, 232, 240)), // Slate 200
                                        );

                                        let is_running = status.status.contains("Running");

                                        // PID & Port
                                        if is_running {
                                            ui.label(
                                                egui::RichText::new(&status.pid)
                                                    .monospace()
                                                    .color(egui::Color32::from_rgb(167, 243, 208)) // Emerald 200
                                            );
                                            let port = match status.name.as_str() {
                                                "Apache" => "80, 443",
                                                "MariaDB/MySQL" => "3306",
                                                "ProFTPD" => "21",
                                                _ => "-",
                                            };
                                            ui.label(
                                                egui::RichText::new(port)
                                                    .monospace()
                                                    .color(egui::Color32::from_rgb(165, 180, 252)) // Indigo 300
                                            );

                                            // Running Status Badge with glow
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    egui::RichText::new("●")
                                                        .color(egui::Color32::from_rgb(74, 222, 128)) // Green 400
                                                        .size(14.0),
                                                );
                                                ui.label(
                                                    egui::RichText::new("Running")
                                                        .color(egui::Color32::from_rgb(134, 239, 172)) // Green 300
                                                        .strong(),
                                                );
                                            });
                                        } else {
                                            ui.label(
                                                egui::RichText::new("-")
                                                    .color(egui::Color32::from_rgb(100, 116, 139)) // Slate 500
                                            );
                                            ui.label(
                                                egui::RichText::new("-")
                                                    .color(egui::Color32::from_rgb(100, 116, 139)) // Slate 500
                                            );
                                            // Stopped Status Badge
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    egui::RichText::new("●")
                                                        .color(egui::Color32::from_rgb(248, 113, 113)) // Red 400
                                                        .size(14.0),
                                                );
                                                ui.label(
                                                    egui::RichText::new("Stopped")
                                                        .color(egui::Color32::from_rgb(252, 165, 165)) // Red 300
                                                        .strong(),
                                                );
                                            });
                                        }

                                        // Premium Action Buttons
                                        ui.horizontal(|ui| {
                                            ui.style_mut().spacing.item_spacing.x = 6.0;
                                            if is_running {
                                                // Stop Button
                                                let stop_btn = egui::Button::new(
                                                    egui::RichText::new("⏹ Stop")
                                                        .size(12.0)
                                                        .color(egui::Color32::from_rgb(252, 165, 165))
                                                )
                                                .fill(egui::Color32::from_rgb(127, 29, 29).linear_multiply(0.5))
                                                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(220, 38, 38)))
                                                .rounding(6.0);
                                                
                                                if ui.add(stop_btn).clicked() {
                                                    self.command_tx
                                                        .send(Command::StopService(
                                                            status.name.clone(),
                                                        ))
                                                        .ok();
                                                }
                                                
                                                // Restart Button
                                                let restart_btn = egui::Button::new(
                                                    egui::RichText::new("🔄 Restart")
                                                        .size(12.0)
                                                        .color(egui::Color32::from_rgb(165, 180, 252))
                                                )
                                                .fill(egui::Color32::from_rgb(55, 48, 163).linear_multiply(0.5))
                                                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(79, 70, 229)))
                                                .rounding(6.0);
                                                
                                                if ui.add(restart_btn).clicked() {
                                                    self.command_tx
                                                        .send(Command::RestartService(
                                                            status.name.clone(),
                                                        ))
                                                        .ok();
                                                }
                                            } else {
                                                // Start Button
                                                let start_btn = egui::Button::new(
                                                    egui::RichText::new("▶ Start")
                                                        .size(12.0)
                                                        .strong()
                                                        .color(egui::Color32::from_rgb(134, 239, 172))
                                                )
                                                .fill(egui::Color32::from_rgb(22, 101, 52).linear_multiply(0.5))
                                                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(22, 163, 74)))
                                                .rounding(6.0);
                                                
                                                if ui.add(start_btn).clicked() {
                                                    self.command_tx
                                                        .send(Command::StartService(
                                                            status.name.clone(),
                                                        ))
                                                        .ok();
                                                }
                                            }

                                            // Admin Button (for Apache and MariaDB)
                                            if status.name == "Apache"
                                                || status.name == "MariaDB/MySQL"
                                            {
                                                let admin_btn = egui::Button::new(
                                                    egui::RichText::new("🌍 Admin")
                                                        .size(12.0)
                                                        .color(egui::Color32::from_rgb(147, 197, 253)) // Blue 300
                                                )
                                                .fill(egui::Color32::from_rgb(29, 78, 216).linear_multiply(0.5))
                                                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(59, 130, 246)))
                                                .rounding(6.0);
                                                
                                                if ui.add(admin_btn).clicked() {
                                                    let url = if status.name == "Apache" {
                                                        "http://localhost"
                                                    } else {
                                                        "http://localhost/phpmyadmin"
                                                    };
                                                    crate::utils::open_in_browser(url).ok();
                                                }
                                            }

                                            // Config Button
                                            let config_btn = egui::Button::new(
                                                egui::RichText::new("⚙ Config")
                                                    .size(12.0)
                                                    .color(egui::Color32::from_rgb(203, 213, 225)) // Slate 300
                                            )
                                            .fill(egui::Color32::from_rgb(51, 65, 85).linear_multiply(0.8))
                                            .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(100, 116, 139)))
                                            .rounding(6.0);
                                            
                                            if ui.add(config_btn).clicked() {
                                                self.config_open = true;
                                                self.config_service = status.name.clone();
                                                self.input_value.clear();
                                                if status.name == "Apache" {
                                                    self.input_value = "80".to_string();
                                                } else if status.name == "phpMyAdmin"
                                                    || status.name.contains("PHP")
                                                {
                                                    self.input_value = "128M".to_string();
                                                }
                                            }
                                        });
                                        ui.end_row();
                                    }
                                });
                        }
                        ActiveTab::Projects => {
                            // Premium Projects Header
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new("📂 My Projects")
                                        .size(18.0)
                                        .strong()
                                        .color(egui::Color32::from_rgb(147, 197, 253)), // Blue 300
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let refresh_btn = egui::Button::new(
                                            egui::RichText::new("🔄 Refresh")
                                                .size(13.0)
                                                .color(egui::Color32::from_rgb(186, 230, 253))
                                        )
                                        .fill(egui::Color32::from_rgb(7, 89, 133).linear_multiply(0.6))
                                        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(14, 165, 233)))
                                        .rounding(8.0);
                                        
                                        if ui.add(refresh_btn).clicked() {
                                            self.command_tx.send(Command::ListProjects).ok();
                                        }
                                    },
                                );
                            });
                            ui.label(
                                egui::RichText::new("📍 Projects are located in /opt/lampp/htdocs")
                                    .italics()
                                    .size(12.0)
                                    .color(egui::Color32::from_rgb(148, 163, 184)), // Slate 400
                            );
                            ui.add_space(20.0);

                            // Premium New Project Card
                            egui::Frame::group(&ctx.style())
                                .fill(egui::Color32::from_rgb(30, 41, 59)) // Slate 800
                                .inner_margin(18.0)
                                .rounding(10.0)
                                .stroke(egui::Stroke::new(1.5, egui::Color32::from_rgb(59, 130, 246).linear_multiply(0.4)))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new("✨ Create New Project")
                                            .strong()
                                            .size(15.0)
                                            .color(egui::Color32::from_rgb(147, 197, 253)) // Blue 300
                                    );
                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.new_project_name)
                                                .hint_text("Project Name (e.g., my-website)")
                                                .desired_width(300.0),
                                        );
                                        
                                        let create_btn = egui::Button::new(
                                            egui::RichText::new("➕ Create Project")
                                                .strong()
                                                .size(13.0)
                                                .color(egui::Color32::from_rgb(134, 239, 172))
                                        )
                                        .fill(egui::Color32::from_rgb(22, 101, 52).linear_multiply(0.6))
                                        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(34, 197, 94)))
                                        .rounding(8.0);
                                        
                                        if ui.add(create_btn).clicked() {
                                            if !self.new_project_name.is_empty() {
                                                self.command_tx
                                                    .send(Command::CreateProject(
                                                        self.new_project_name.clone(),
                                                    ))
                                                    .ok();
                                                self.new_project_name.clear();
                                            }
                                        }
                                    });
                                });

                            ui.add_space(20.0);
                            ui.label(
                                egui::RichText::new("📦 Existing Projects")
                                    .strong()
                                    .size(15.0)
                                    .color(egui::Color32::from_rgb(203, 213, 225)) // Slate 300
                            );
                            ui.add_space(10.0);

                            egui::ScrollArea::vertical()
                                .id_salt("projects_scroll_area")
                                .max_height(350.0)
                                .show(ui, |ui| {
                                    if self.projects.is_empty() {
                                        ui.vertical_centered(|ui| {
                                            ui.add_space(40.0);
                                            ui.label(
                                                egui::RichText::new("📭 No projects found")
                                                    .size(14.0)
                                                    .color(egui::Color32::from_rgb(148, 163, 184))
                                            );
                                            ui.label(
                                                egui::RichText::new("Create your first project above!")
                                                    .size(12.0)
                                                    .italics()
                                                    .color(egui::Color32::from_rgb(100, 116, 139))
                                            );
                                        });
                                    } else {
                                        egui::Grid::new("projects_grid")
                                            .num_columns(1)
                                            .spacing([0.0, 12.0])
                                            .striped(false)
                                            .show(ui, |ui| {
                                                for project in &self.projects {
                                                    egui::Frame::group(&ctx.style())
                                                    .fill(egui::Color32::from_rgb(30, 41, 59)) // Slate 800
                                                    .inner_margin(14.0)
                                                    .rounding(8.0)
                                                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(51, 65, 85))) // Slate 700
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            ui.label(egui::RichText::new("📦").size(22.0));
                                                            ui.vertical(|ui| {
                                                                 ui.label(
                                                                     egui::RichText::new(project)
                                                                         .size(15.0)
                                                                         .strong()
                                                                         .color(egui::Color32::from_rgb(226, 232, 240)) // Slate 200
                                                                 );
                                                                 ui.label(
                                                                     egui::RichText::new(format!("http://localhost/{}", project))
                                                                         .size(11.0)
                                                                         .color(egui::Color32::from_rgb(148, 163, 184)) // Slate 400
                                                                 );
                                                            });
                                                            
                                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                                // Files Button
                                                                let files_btn = egui::Button::new(
                                                                    egui::RichText::new("📂 Files")
                                                                        .size(12.0)
                                                                        .color(egui::Color32::from_rgb(253, 224, 71)) // Yellow 300
                                                                )
                                                                .fill(egui::Color32::from_rgb(113, 63, 18).linear_multiply(0.6))
                                                                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(202, 138, 4)))
                                                                .rounding(6.0);
                                                                
                                                                if ui.add(files_btn).clicked() {
                                                                    let path = format!("/opt/lampp/htdocs/{}", project);
                                                                    crate::utils::open_in_file_manager(&path).ok(); 
                                                                }
                                                                
                                                                // Open Button
                                                                let open_btn = egui::Button::new(
                                                                    egui::RichText::new("🌐 Open")
                                                                        .size(12.0)
                                                                        .color(egui::Color32::from_rgb(147, 197, 253)) // Blue 300
                                                                )
                                                                .fill(egui::Color32::from_rgb(29, 78, 216).linear_multiply(0.6))
                                                                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(59, 130, 246)))
                                                                .rounding(6.0);
                                                                
                                                                if ui.add(open_btn).clicked() {
                                                                    let url = format!("http://localhost/{}", project);
                                                                    crate::utils::open_in_browser(&url).ok();
                                                                }
                                                            });
                                                        });
                                                    });
                                                ui.end_row();
                                                }
                                            });
                                    }
                                });
                        }
                        ActiveTab::System => {
                            ui.heading("💻 System Health");
                            ui.add_space(5.0);
                            ui.horizontal(|ui| {
                                ui.label("PHP Version:");
                                ui.label(
                                    egui::RichText::new(&self.php_version)
                                        .monospace()
                                        .strong()
                                        .color(egui::Color32::LIGHT_BLUE),
                                );
                            });

                            ui.add_space(20.0);
                            ui.separator();
                            ui.add_space(10.0);
                            ui.label(egui::RichText::new("Dependencies Check").strong());
                            ui.add_space(5.0);

                            egui::Grid::new("system_grid")
                                .num_columns(3)
                                .spacing([40.0, 10.0])
                                .striped(true)
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new("Component").strong());
                                    ui.label(egui::RichText::new("Internal Name").strong());
                                    ui.label(egui::RichText::new("Status").strong());
                                    ui.end_row();

                                    for (name, pkg, installed) in &self.system_status {
                                        ui.label(name);
                                        ui.label(
                                            egui::RichText::new(pkg)
                                                .monospace()
                                                .color(egui::Color32::GRAY),
                                        );
                                        if *installed {
                                            ui.label(
                                                egui::RichText::new("✔ Installed")
                                                    .color(egui::Color32::GREEN),
                                            );
                                        } else {
                                            ui.label(
                                                egui::RichText::new("✖ Missing")
                                                    .color(egui::Color32::RED),
                                            );
                                        }
                                        ui.end_row();
                                    }
                                });

                            ui.add_space(20.0);
                            if ui.button("🔄 Re-check System").clicked() {
                                self.command_tx.send(Command::CheckDependencies).ok();
                                self.command_tx.send(Command::CheckPHPVersion).ok();
                            }
                        }
                    }
                });

                ui.add_space(20.0);
                ui.label(egui::RichText::new("📋 Event Log").strong());
                egui::Frame::dark_canvas(&ctx.style())
                    .inner_margin(10.0)
                    .rounding(5.0)
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("event_log_scroll_area")
                            .auto_shrink([false, false])
                            .max_height(120.0)
                            .stick_to_bottom(true)
                            .show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                let logs = self.logs.lock().unwrap();
                                for log in logs.iter() {
                                    let text = egui::RichText::new(format!("> {}", log))
                                        .font(egui::FontId::monospace(12.0))
                                        .color(egui::Color32::from_rgb(200, 200, 200));
                                    ui.label(text);
                                }
                            });
                    });
                
                ui.add_space(15.0);
                ui.separator();
                ui.add_space(10.0);
                
                // Footer
                ui.vertical_centered(|ui| {
                    ui.label(
                        egui::RichText::new("LAMPP Manager for Arch Linux • by @akbarbjirr")
                            .size(11.0)
                            .color(egui::Color32::from_white_alpha(128)),
                    );
                });
            });
        if self.config_open {
            egui::Window::new(format!("Configure {}", self.config_service))
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    if self.config_service == "Apache" {
                        ui.label("Apache Port:");
                        ui.text_edit_singleline(&mut self.input_value);
                        if ui.button("Apply").clicked() {
                            self.command_tx
                                .send(Command::ConfigureApachePort(self.input_value.clone()))
                                .ok();
                            self.config_open = false;
                        }
                    } else if self.config_service == "MariaDB/MySQL" {
                        ui.label("Root Password:");
                        ui.text_edit_singleline(&mut self.input_value);
                        if ui.button("Apply").clicked() {
                            self.command_tx
                                .send(Command::ConfigureMariaDBPassword(self.input_value.clone()))
                                .ok();
                            self.config_open = false;
                        }
                        ui.add_space(10.0);
                        if ui
                            .button("Repair / Fix (Delete aria_log_control)")
                            .clicked()
                        {
                            self.command_tx.send(Command::RepairMariaDB).ok();
                            self.config_open = false;
                        }
                    } else if self.config_service == "phpMyAdmin" {
                        ui.label("PHP Memory Limit:");
                        ui.text_edit_singleline(&mut self.input_value);
                        if ui.button("Apply").clicked() {
                            self.command_tx
                                .send(Command::ConfigurePhpMemory(self.input_value.clone()))
                                .ok();
                            self.config_open = false;
                        }
                    } else {
                        ui.label("No configuration available for this service.");
                    }
                    if ui.button("Close").clicked() {
                        self.config_open = false;
                    }
                });
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(500));
    }
}
