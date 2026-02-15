use anyhow::{anyhow, Result};
use std::fs;
use std::path::Path;
use std::process::Command;

const HTDOCS_PATH: &str = "/opt/lampp/htdocs";

pub async fn list_projects() -> Result<Vec<String>> {
    let mut projects = Vec::new();
    if Path::new(HTDOCS_PATH).exists() {
        for entry in fs::read_dir(HTDOCS_PATH)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    if !name.starts_with('.') {
                        projects.push(name.to_string());
                    }
                }
            }
        }
    }
    projects.sort();
    Ok(projects)
}

pub async fn create_project(name: &str) -> Result<()> {
    let path = Path::new(HTDOCS_PATH).join(name);
    if path.exists() {
        return Err(anyhow!("Project '{}' already exists", name));
    }
    fs::create_dir_all(&path)?;
    let index_php = format!(
        "<?php\necho '<h1>Welcome to {}</h1>';\nphpinfo();\n?>",
        name
    );
    let index_path = path.join("index.php");
    fs::write(&index_path, index_php)?;
    if let Ok(user) = std::env::var("SUDO_USER") {
        let uid_output = Command::new("id").arg("-u").arg(&user).output()?;
        let gid_output = Command::new("id").arg("-g").arg(&user).output()?;

        if let (Ok(uid_str), Ok(gid_str)) = (
            String::from_utf8(uid_output.stdout),
            String::from_utf8(gid_output.stdout),
        ) {
            if let (Ok(uid), Ok(gid)) =
                (uid_str.trim().parse::<u32>(), gid_str.trim().parse::<u32>())
            {
                use std::os::unix::fs::chown;
                chown(&path, some_uid(uid), some_gid(gid)).ok();
                chown(&index_path, some_uid(uid), some_gid(gid)).ok();
            }
        }
    }
    Command::new("chmod")
        .args(["755", path.to_str().unwrap()])
        .status()?;
    Command::new("chmod")
        .args(["644", index_path.to_str().unwrap()])
        .status()?;

    Ok(())
}

fn some_uid(uid: u32) -> Option<u32> {
    Some(uid)
}
fn some_gid(gid: u32) -> Option<u32> {
    Some(gid)
}

pub fn open_in_file_manager(path: &str) -> Result<()> {
    run_as_user("xdg-open", &[path])
}

pub fn open_in_browser(url: &str) -> Result<()> {
    run_as_user("xdg-open", &[url])
}

fn run_as_user(cmd: &str, args: &[&str]) -> Result<()> {
    if let Ok(user) = std::env::var("SUDO_USER") {
        if !user.is_empty() {
            let home = format!("/home/{}", user);

            // Detect desktop environment and use appropriate command
            let (actual_cmd, actual_args): (String, Vec<String>) = if cmd == "xdg-open" {
                // Try to detect file manager or browser
                let target = args.get(0).unwrap_or(&"");

                if target.starts_with("http://") || target.starts_with("https://") {
                    // It's a URL - try common browsers
                    let browsers = ["firefox", "chromium", "google-chrome", "brave", "opera"];
                    let mut found_browser = None;

                    for browser in &browsers {
                        if Command::new("which")
                            .arg(browser)
                            .output()
                            .map(|o| o.status.success())
                            .unwrap_or(false)
                        {
                            found_browser = Some(browser.to_string());
                            break;
                        }
                    }

                    if let Some(browser) = found_browser {
                        (browser, args.iter().map(|s| s.to_string()).collect())
                    } else {
                        (
                            cmd.to_string(),
                            args.iter().map(|s| s.to_string()).collect(),
                        )
                    }
                } else {
                    let file_managers =
                        ["thunar", "nautilus", "dolphin", "nemo", "pcmanfm", "caja"];
                    let mut found_fm = None;

                    for fm in &file_managers {
                        if Command::new("which")
                            .arg(fm)
                            .output()
                            .map(|o| o.status.success())
                            .unwrap_or(false)
                        {
                            found_fm = Some(fm.to_string());
                            break;
                        }
                    }

                    if let Some(fm) = found_fm {
                        (fm, args.iter().map(|s| s.to_string()).collect())
                    } else {
                        (
                            cmd.to_string(),
                            args.iter().map(|s| s.to_string()).collect(),
                        )
                    }
                }
            } else {
                (
                    cmd.to_string(),
                    args.iter().map(|s| s.to_string()).collect(),
                )
            };

            let mut command = Command::new("sudo");
            command.args(["-u", &user]);

            // Set environment variables
            command.env("HOME", &home);
            if let Ok(display) = std::env::var("DISPLAY") {
                command.env("DISPLAY", display);
            }
            if let Ok(xauth) = std::env::var("XAUTHORITY") {
                command.env("XAUTHORITY", xauth);
            } else {
                // Try default location
                command.env("XAUTHORITY", format!("{}/.Xauthority", home));
            }
            if let Ok(dbus) = std::env::var("DBUS_SESSION_BUS_ADDRESS") {
                command.env("DBUS_SESSION_BUS_ADDRESS", dbus);
            }

            command.arg(&actual_cmd);
            command.args(&actual_args);

            command.spawn()?;
            return Ok(());
        }
    }
    // Fallback if not sudo
    Command::new(cmd).args(args).spawn()?;
    Ok(())
}

pub async fn get_php_version() -> Result<String> {
    // Prefer the XAMPP PHP version
    let php_bin = "/opt/lampp/bin/php";
    let cmd = if Path::new(php_bin).exists() {
        php_bin
    } else {
        "php"
    };

    let output = Command::new(cmd).arg("-v").output();
    match output {
        Ok(o) => {
            let s = String::from_utf8_lossy(&o.stdout);
            // Parse for "PHP 8.x.x"
            let first_line = s.lines().next().unwrap_or("Unknown");
            if let Some(v) = first_line.split_whitespace().nth(1) {
                Ok(v.to_string())
            } else {
                Ok(first_line.to_string())
            }
        }
        Err(_) => Ok("Not installed".to_string()),
    }
}

pub async fn check_package_installed(item: &str) -> Result<bool> {
    let path = match item {
        "httpd" => "/opt/lampp/bin/httpd",
        "mariadb" | "mysql" => "/opt/lampp/bin/mysql",
        "php" => "/opt/lampp/bin/php",
        "php-fpm" => "/opt/lampp/bin/php",
        "phpmyadmin" => "/opt/lampp/phpmyadmin",
        "openssl" => "/usr/bin/openssl",
        _ => return Ok(false),
    };

    Ok(std::path::Path::new(path).exists())
}

pub async fn set_apache_port(port: &str) -> Result<()> {
    let config_path = "/opt/lampp/etc/httpd.conf";
    let content = fs::read_to_string(config_path)?;

    let new_content = if content.contains("Listen") {
        let re = regex::Regex::new(r"Listen\s+\d+")?;
        re.replace_all(&content, &format!("Listen {}", port))
            .to_string()
    } else {
        format!("{}\nListen {}", content, port)
    };

    let temp_file = "/tmp/httpd.conf.tmp";
    fs::write(temp_file, new_content)?;

    Command::new("sudo")
        .args(["cp", temp_file, config_path])
        .status()?;

    println!("  ✓ Apache port configured to {}", port);
    Ok(())
}

pub async fn set_php_memory(memory_limit: &str) -> Result<()> {
    let php_ini = "/opt/lampp/etc/php.ini";
    let content = fs::read_to_string(php_ini)?;

    let new_content = if content.contains("memory_limit") {
        let re = regex::Regex::new(r"memory_limit\s*=\s*.*")?;
        re.replace_all(&content, &format!("memory_limit = {}", memory_limit))
            .to_string()
    } else {
        format!("{}\nmemory_limit = {}", content, memory_limit)
    };

    let temp_file = "/tmp/php.ini.tmp";
    fs::write(temp_file, new_content)?;

    Command::new("sudo")
        .args(["cp", temp_file, php_ini])
        .status()?;

    println!("  ✓ PHP memory limit configured to {}", memory_limit);
    Ok(())
}

pub async fn set_mariadb_root_password(password: &str) -> Result<()> {
    Command::new("sudo")
        .args([
            "/opt/lampp/bin/mysql",
            "-e",
            &format!(
                "ALTER USER 'root'@'localhost' IDENTIFIED BY '{}';",
                password
            ),
        ])
        .status()?;

    println!("  ✓ MariaDB root password configured");

    Ok(())
}

pub async fn repair_mariadb() -> Result<()> {
    let aria_log = "/opt/lampp/var/mysql/aria_log_control";
    if Path::new(aria_log).exists() {
        println!("Removing {}", aria_log);
        Command::new("sudo").args(["rm", "-f", aria_log]).status()?;
    }
    println!("Removing PID files...");
    Command::new("sudo")
        .args(["bash", "-c", "rm -f /opt/lampp/var/mysql/*.pid"])
        .status()?;

    Ok(())
}

pub fn check_root() -> bool {
    let uid = unsafe { libc::getuid() };
    uid == 0
}
