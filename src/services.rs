use anyhow::{anyhow, Result};
use async_trait::async_trait;
use std::process::Command;

#[async_trait]
pub trait Service {
    async fn start(&self) -> Result<()>;
    async fn stop(&self) -> Result<()>;
    async fn restart(&self) -> Result<()>;
    async fn is_running(&self) -> Result<bool>;
    async fn get_pid(&self) -> Result<Option<u32>>;
}

pub struct ApacheService {
    bin_path: String,
}

impl ApacheService {
    pub fn new() -> Result<Self> {
        Ok(Self {
            bin_path: "/opt/lampp/xampp".to_string(),
        })
    }
}

#[async_trait]
impl Service for ApacheService {
    async fn start(&self) -> Result<()> {
        let output = Command::new("sudo")
            .arg("-E")
            .args([&self.bin_path, "startapache"])
            .output()?;

        println!(
            "Apache Start Output: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        println!(
            "Apache Start Error: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        if output.status.success() {
            Ok(())
        } else {
            Err(anyhow!(
                "Failed to start Apache: {}",
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    }

    async fn stop(&self) -> Result<()> {
        let output = Command::new("sudo")
            .args([&self.bin_path, "stopapache"])
            .output()?;

        if output.status.success() {
            Ok(())
        } else {
            Err(anyhow!(
                "Failed to stop Apache: {}",
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    }

    async fn restart(&self) -> Result<()> {
        let output = Command::new("sudo")
            .args([&self.bin_path, "restartapache"])
            .output()?;

        if output.status.success() {
            Ok(())
        } else {
            Err(anyhow!(
                "Failed to restart Apache: {}",
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    }

    async fn is_running(&self) -> Result<bool> {
        let output = Command::new(&self.bin_path).arg("status").output()?;
        let status_str = String::from_utf8_lossy(&output.stdout);
        Ok(status_str.contains("Apache is running"))
    }

    async fn get_pid(&self) -> Result<Option<u32>> {
        let output = Command::new("pgrep").arg("httpd").output()?;

        if output.status.success() {
            let pid_str = String::from_utf8_lossy(&output.stdout);
            if let Some(pid) = pid_str.lines().next() {
                return Ok(pid.parse().ok());
            }
        }
        Ok(None)
    }
}

pub struct MariaDBService {
    bin_path: String,
}

impl MariaDBService {
    pub fn new() -> Result<Self> {
        Ok(Self {
            bin_path: "/opt/lampp/xampp".to_string(),
        })
    }
}

#[async_trait]
impl Service for MariaDBService {
    async fn start(&self) -> Result<()> {
        let output = Command::new("sudo")
            .arg("-E")
            .args([&self.bin_path, "startmysql"])
            .output()?;

        println!(
            "MySQL Start Output: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        println!(
            "MySQL Start Error: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        if output.status.success() {
            Ok(())
        } else {
            Err(anyhow!(
                "Failed to start MySQL: {}",
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    }

    async fn stop(&self) -> Result<()> {
        let output = Command::new("sudo")
            .args([&self.bin_path, "stopmysql"])
            .output()?;

        if output.status.success() {
            Ok(())
        } else {
            Err(anyhow!(
                "Failed to stop MySQL: {}",
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    }

    async fn restart(&self) -> Result<()> {
        let output = Command::new("sudo")
            .args([&self.bin_path, "restartmysql"])
            .output()?;

        if output.status.success() {
            Ok(())
        } else {
            Err(anyhow!(
                "Failed to restart MySQL: {}",
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    }

    async fn is_running(&self) -> Result<bool> {
        // Fallback to xampp status script first as it's the source of truth
        let output = Command::new("sudo")
            .args(["/opt/lampp/xampp", "status"])
            .output()?;
        let status_str = String::from_utf8_lossy(&output.stdout);
        if status_str.contains("MySQL is running") {
            return Ok(true);
        }

        // Just check if any mysqld is running
        let specific_proc = Command::new("pgrep").arg("mysqld").output();

        if let Ok(o) = specific_proc {
            if o.status.success() {
                return Ok(true);
            }
        }

        Ok(false)
    }

    async fn get_pid(&self) -> Result<Option<u32>> {
        // Try pgrep with correct process name which is likely mysqld or mariadbd
        let output = Command::new("pgrep").arg("mysqld").output()?;

        if output.status.success() {
            let pid_str = String::from_utf8_lossy(&output.stdout);
            if let Some(pid) = pid_str.lines().next() {
                return Ok(pid.parse().ok());
            }
        }
        Ok(None)
    }
}

pub struct ProFTPDService {
    bin_path: String,
}

impl ProFTPDService {
    pub fn new() -> Result<Self> {
        Ok(Self {
            bin_path: "/opt/lampp/xampp".to_string(),
        })
    }
}

#[async_trait]
impl Service for ProFTPDService {
    async fn start(&self) -> Result<()> {
        println!("  ℹ  FTP is managed by XAMPP, starting FTP...");
        let output = Command::new("sudo")
            .arg("-E")
            .args([&self.bin_path, "startftp"])
            .output()?;

        println!(
            "FTP Start Output: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        println!(
            "FTP Start Error: {}",
            String::from_utf8_lossy(&output.stderr)
        );

        if output.status.success() {
            Ok(())
        } else {
            Err(anyhow!(
                "Failed to start FTP: {}",
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    }

    async fn stop(&self) -> Result<()> {
        let output = Command::new("sudo")
            .args([&self.bin_path, "stopftp"])
            .output()?;

        if output.status.success() {
            Ok(())
        } else {
            Err(anyhow!(
                "Failed to stop FTP: {}",
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    }

    async fn restart(&self) -> Result<()> {
        let output = Command::new("sudo")
            .args([&self.bin_path, "restartftp"])
            .output()?;

        if output.status.success() {
            Ok(())
        } else {
            Err(anyhow!(
                "Failed to restart FTP: {}",
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    }

    async fn is_running(&self) -> Result<bool> {
        let output = Command::new(&self.bin_path).arg("status").output()?;
        let status_str = String::from_utf8_lossy(&output.stdout);
        Ok(status_str.contains("ProFTPD is running"))
    }

    async fn get_pid(&self) -> Result<Option<u32>> {
        let output = Command::new("pgrep").arg("proftpd").output()?;

        if output.status.success() {
            let pid_str = String::from_utf8_lossy(&output.stdout);
            if let Some(pid) = pid_str.lines().next() {
                return Ok(pid.parse().ok());
            }
        }
        Ok(None)
    }
}
