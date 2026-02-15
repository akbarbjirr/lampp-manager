use crate::services::*;
use anyhow::Result;
use colored::Colorize;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct ServiceStatus {
    pub name: String,
    pub status: String,
    pub pid: String,
}

pub struct LamppManager {
    services: HashMap<String, Box<dyn Service + Send + Sync>>,
}

impl LamppManager {
    pub fn new() -> Result<Self> {
        let mut services: HashMap<String, Box<dyn Service + Send + Sync>> = HashMap::new();

        services.insert("Apache".to_string(), Box::new(ApacheService::new()?));
        services.insert(
            "MariaDB/MySQL".to_string(),
            Box::new(MariaDBService::new()?),
        );
        services.insert("ProFTPD".to_string(), Box::new(ProFTPDService::new()?));

        Ok(Self { services })
    }

    pub async fn start_all(&self) -> Result<()> {
        println!("\n{}", "Starting all LAMPP services...".blue().bold());

        for (name, service) in &self.services {
            if !service.is_running().await? {
                service.start().await?;
                println!("  ✓ {} started", name.green());
            } else {
                println!("  ○ {} already running", name.yellow());
            }
        }

        Ok(())
    }

    pub async fn stop_all(&self) -> Result<()> {
        println!("\n{}", "Stopping all LAMPP services...".blue().bold());

        for (name, service) in &self.services {
            if service.is_running().await? {
                service.stop().await?;
                println!("  ✓ {} stopped", name.green());
            } else {
                println!("  ○ {} already stopped", name.yellow());
            }
        }

        Ok(())
    }

    pub async fn restart_all(&self) -> Result<()> {
        println!("\n{}", "Restarting all LAMPP services...".blue().bold());
        self.stop_all().await?;
        tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;
        self.start_all().await?;
        Ok(())
    }

    pub async fn start_service(&self, service_name: &str) -> Result<()> {
        if let Some(service) = self.services.get(service_name) {
            service.start().await?;
            println!("  ✓ {} started", service_name.green());
        }
        Ok(())
    }

    pub async fn stop_service(&self, service_name: &str) -> Result<()> {
        if let Some(service) = self.services.get(service_name) {
            service.stop().await?;
            println!("  ✓ {} stopped", service_name.green());
        }
        Ok(())
    }

    pub async fn restart_service(&self, service_name: &str) -> Result<()> {
        if let Some(service) = self.services.get(service_name) {
            service.restart().await?;
            println!("  ✓ {} restarted", service_name.green());
        }
        Ok(())
    }

    pub async fn get_all_status(&self) -> Result<Vec<ServiceStatus>> {
        let mut statuses = Vec::new();

        for (name, service) in &self.services {
            let running = service.is_running().await?;
            let pid = if running {
                service
                    .get_pid()
                    .await?
                    .map_or("N/A".to_string(), |p: u32| p.to_string())
            } else {
                "Stopped".to_string()
            };

            statuses.push(ServiceStatus {
                name: name.clone(),
                status: if running {
                    "Running".green().to_string()
                } else {
                    "Stopped".red().to_string()
                },
                pid,
            });
        }

        Ok(statuses)
    }
}
