use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use colored::*;
use indicatif::{ProgressBar, ProgressStyle};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;
use tokio::fs::File;
use tokio::io::AsyncReadExt;

#[derive(Parser)]
#[command(name = "chunkstream")]
#[command(about = "ChunkStream Pro CLI - Smart File Transfer with Erasure Coding", long_about = None)]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Server URL (default: http://localhost:3000)
    #[arg(short, long, default_value = "http://localhost:3000")]
    server: String,
}

#[derive(Subcommand)]
enum Commands {
    /// Send a file to a receiver
    Send {
        /// File path to send
        file: PathBuf,

        /// Receiver address (format: IP:PORT)
        #[arg(short, long)]
        remote: String,

        /// Priority (High, Normal, Low)
        #[arg(short, long, default_value = "Normal")]
        priority: String,

        /// Wait for transfer to complete
        #[arg(short, long)]
        wait: bool,
    },

    /// Check transfer status
    Status {
        /// Session ID to check
        session_id: String,
    },

    /// List active transfers
    List {
        /// Show only active transfers
        #[arg(short, long)]
        active: bool,
    },

    /// Run a demo scenario
    Demo {
        /// Scenario name (f1-telemetry, disaster-zone, mobile-clinic)
        scenario: String,

        /// File to transfer (optional, will create test file if not provided)
        #[arg(short, long)]
        file: Option<PathBuf>,
    },
}

#[derive(Debug, Serialize, Deserialize)]
struct TransferResponse {
    session_id: String,
    message: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct TransferProgress {
    session_id: String,
    status: TransferStatus,
    progress_percent: Option<f64>,
    current_speed_bps: Option<u64>,
    estimated_completion: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
enum TransferStatus {
    SimpleStatus(String), // "Active" or "Completed"
    Failed { reason: String },
}

impl TransferStatus {
    fn is_active(&self) -> bool {
        matches!(self, TransferStatus::SimpleStatus(s) if s == "Active")
    }

    fn is_completed(&self) -> bool {
        matches!(self, TransferStatus::SimpleStatus(s) if s == "Completed")
    }

    fn is_failed(&self) -> bool {
        matches!(self, TransferStatus::Failed { .. })
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct ActiveTransfersResponse {
    active_transfers: Vec<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Send {
            file,
            remote,
            priority,
            wait,
        } => {
            send_file(&cli.server, file, remote, priority, wait).await?;
        }
        Commands::Status { session_id } => {
            check_status(&cli.server, session_id).await?;
        }
        Commands::List { active } => {
            list_transfers(&cli.server, active).await?;
        }
        Commands::Demo { scenario, file } => {
            run_demo(&cli.server, scenario, file).await?;
        }
    }

    Ok(())
}

async fn send_file(
    server: &str,
    file_path: PathBuf,
    remote: String,
    priority: String,
    wait: bool,
) -> Result<()> {
    // Check if file exists
    if !file_path.exists() {
        anyhow::bail!("File not found: {}", file_path.display());
    }

    // Read file
    let mut file = File::open(&file_path)
        .await
        .context("Failed to open file")?;
    let metadata = file.metadata().await.context("Failed to read metadata")?;
    let file_size = metadata.len();

    println!(
        "{} Sending: {} ({:.2} MB)",
        "📤".bold(),
        file_path.display().to_string().cyan(),
        file_size as f64 / 1_048_576.0
    );
    println!(
        "   Remote: {} | Priority: {}",
        remote.yellow(),
        priority.green()
    );

    let mut contents = Vec::new();
    file.read_to_end(&mut contents)
        .await
        .context("Failed to read file")?;

    // Upload file
    let client = reqwest::Client::new();
    let form = reqwest::multipart::Form::new()
        .text("priority", priority)
        .text("receiver_addr", remote)
        .part(
            "file",
            reqwest::multipart::Part::bytes(contents)
                .file_name(
                    file_path
                        .file_name()
                        .unwrap()
                        .to_string_lossy()
                        .to_string(),
                )
                .mime_str("application/octet-stream")?,
        );

    let spinner = ProgressBar::new_spinner();
    spinner.set_style(
        ProgressStyle::default_spinner()
            .template("{spinner:.green} {msg}")
            .unwrap(),
    );
    spinner.set_message("Initiating transfer...");
    spinner.enable_steady_tick(Duration::from_millis(100));

    let response = client
        .post(format!("{}/api/v1/upload", server))
        .multipart(form)
        .send()
        .await
        .context("Failed to send request")?;

    spinner.finish_and_clear();

    if !response.status().is_success() {
        let error_text = response.text().await.unwrap_or_default();
        anyhow::bail!("Transfer failed: {}", error_text);
    }

    let transfer_response: TransferResponse = response
        .json()
        .await
        .context("Failed to parse response")?;

    println!(
        "{} Transfer initiated: {}",
        "✅".bold(),
        transfer_response.session_id.bright_blue()
    );

    if wait {
        println!("\nWaiting for transfer to complete...\n");
        monitor_transfer(server, &transfer_response.session_id, file_size).await?;
    } else {
        println!(
            "\n{} Use '{}' to check status",
            "💡".bold(),
            format!("chunkstream status {}", transfer_response.session_id).bright_black()
        );
    }

    Ok(())
}

async fn monitor_transfer(server: &str, session_id: &str, _file_size: u64) -> Result<()> {
    let pb = ProgressBar::new(100);
    pb.set_style(
        ProgressStyle::default_bar()
            .template(
                "[{bar:40.cyan/blue}] {percent}% | {bytes}/{total_bytes} | {bytes_per_sec} | ETA: {eta}",
            )
            .unwrap()
            .progress_chars("█▓▒░ "),
    );

    pb.set_length(100);

    let client = reqwest::Client::new();
    let mut last_progress = 0.0;

    loop {
        tokio::time::sleep(Duration::from_millis(500)).await;

        let response = client
            .get(format!("{}/api/v1/transfers/{}/progress", server, session_id))
            .send()
            .await;

        match response {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(progress) = resp.json::<TransferProgress>().await {
                    if progress.status.is_completed() {
                        pb.set_position(100);
                        pb.finish_with_message("Done!");
                        println!(
                            "\n{} Transfer completed successfully!",
                            "✅".bold().green()
                        );
                        break;
                    } else if progress.status.is_failed() {
                        if let TransferStatus::Failed { reason } = progress.status {
                            pb.abandon_with_message("Failed");
                            println!(
                                "\n{} Transfer failed: {}",
                                "❌".bold().red(),
                                reason.red()
                            );
                            anyhow::bail!("Transfer failed: {}", reason);
                        }
                    } else if progress.status.is_active() {
                            if let Some(percent) = progress.progress_percent {
                                // Cap at 100% to avoid display issues
                                let capped_percent = if percent > 100.0 { 100.0 } else { percent };
                                pb.set_position(capped_percent as u64);
                                
                                if let Some(speed) = progress.current_speed_bps {
                                    let speed_mbps = speed as f64 / 1_000_000.0;
                                    pb.set_message(format!("{:.1} Mbps", speed_mbps));
                                }

                                last_progress = capped_percent;
                            }
                        }
                }
            }
            Ok(resp) if resp.status().as_u16() == 404 => {
                if last_progress > 95.0 {
                    // Likely completed
                    pb.finish_with_message("Done!");
                    println!(
                        "\n{} Transfer completed successfully!",
                        "✅".bold().green()
                    );
                    break;
                } else {
                    pb.abandon_with_message("Not found");
                    anyhow::bail!("Transfer not found");
                }
            }
            _ => {
                // Continue polling on temporary errors
                continue;
            }
        }
    }

    Ok(())
}

async fn check_status(server: &str, session_id: String) -> Result<()> {
    let client = reqwest::Client::new();
    let response = client
        .get(format!(
            "{}/api/v1/transfers/{}/progress",
            server, session_id
        ))
        .send()
        .await
        .context("Failed to connect to server")?;

    if !response.status().is_success() {
        if response.status().as_u16() == 404 {
            println!("{} Transfer not found: {}", "❌".bold(), session_id.red());
            println!(
                "\n{} The transfer may have completed or been removed.",
                "💡".bold()
            );
        } else {
            anyhow::bail!("Failed to get status: {}", response.status());
        }
        return Ok(());
    }

    let progress: TransferProgress = response
        .json()
        .await
        .context("Failed to parse response")?;

    println!("\n{} Transfer Status\n", "📊".bold());
    println!("Session ID: {}", progress.session_id.bright_blue());

    if progress.status.is_active() {
        println!("Status:     {}", "Active".green().bold());
        if let Some(percent) = progress.progress_percent {
            println!("Progress:   {:.1}%", percent);

            // Visual progress bar
            let bar_width = 40;
            let filled = (percent * bar_width as f64 / 100.0) as usize;
            let bar = format!(
                "[{}{}]",
                "█".repeat(filled).cyan(),
                "░".repeat(bar_width - filled).bright_black()
            );
            println!("            {}", bar);
        }
        if let Some(speed) = progress.current_speed_bps {
            let speed_mbps = speed as f64 / 1_000_000.0;
            println!("Speed:      {:.1} Mbps", speed_mbps);
        }
        if let Some(eta) = progress.estimated_completion {
            println!("ETA:        {}", eta);
        }
    } else if progress.status.is_completed() {
        println!("Status:     {}", "Completed".green().bold());
        println!("Progress:   100%");
    } else if progress.status.is_failed() {
        if let TransferStatus::Failed { reason } = progress.status {
            println!("Status:     {}", "Failed".red().bold());
            println!("Reason:     {}", reason.red());
        }
    }

    println!();
    Ok(())
}

async fn list_transfers(server: &str, _active_only: bool) -> Result<()> {
    let client = reqwest::Client::new();
    let response = client
        .get(format!("{}/api/v1/transfers", server))
        .send()
        .await
        .context("Failed to connect to server")?;

    if !response.status().is_success() {
        anyhow::bail!("Failed to list transfers: {}", response.status());
    }

    let transfers: ActiveTransfersResponse = response
        .json()
        .await
        .context("Failed to parse response")?;

    if transfers.active_transfers.is_empty() {
        println!("{} No active transfers", "ℹ️".bold());
        return Ok(());
    }

    println!(
        "\n{} Active Transfers ({})\n",
        "📋".bold(),
        transfers.active_transfers.len().to_string().cyan()
    );

    for session_id in transfers.active_transfers {
        // Get details for each transfer
        if let Ok(resp) = client
            .get(format!(
                "{}/api/v1/transfers/{}/progress",
                server, session_id
            ))
            .send()
            .await
        {
            if let Ok(progress) = resp.json::<TransferProgress>().await {
                print!("  {} ", session_id.bright_blue());

                if progress.status.is_active() {
                    print!("{} ", "●".green());
                    if let Some(percent) = progress.progress_percent {
                        print!("{:.1}% ", percent);
                    }
                    if let Some(speed) = progress.current_speed_bps {
                        let speed_mbps = speed as f64 / 1_000_000.0;
                        print!("({:.1} Mbps)", speed_mbps);
                    }
                } else if progress.status.is_completed() {
                    print!("{} Completed", "✓".green());
                } else if progress.status.is_failed() {
                    print!("{} Failed", "✗".red());
                }
                println!();
            }
        }
    }

    println!();
    Ok(())
}

async fn run_demo(server: &str, scenario: String, file: Option<PathBuf>) -> Result<()> {
    println!("\n{} Demo Mode: {}\n", "🎮".bold(), scenario.cyan().bold());

    let (description, packet_loss, latency) = match scenario.as_str() {
        "f1-telemetry" => (
            "Formula 1 race car transmitting telemetry at 300+ km/h",
            15.0,
            50,
        ),
        "disaster-zone" => (
            "Emergency response team in disaster area with poor connectivity",
            30.0,
            200,
        ),
        "mobile-clinic" => (
            "Rural mobile medical clinic with satellite internet",
            20.0,
            150,
        ),
        _ => {
            anyhow::bail!(
                "Unknown scenario: {}. Available: f1-telemetry, disaster-zone, mobile-clinic",
                scenario
            );
        }
    };

    println!("Scenario:     {}", description);
    println!("Packet Loss:  {}%", packet_loss.to_string().yellow());
    println!("Latency:      {}ms", latency.to_string().yellow());
    println!();

    // Use provided file or create a test file
    let file_to_send = if let Some(f) = file {
        f
    } else {
        println!("{} Creating test file...", "📝".bold());
        let test_file = PathBuf::from("/tmp/chunkstream_demo.bin");
        
        // Create a test file
        let test_data = vec![0u8; 10 * 1024 * 1024]; // 10 MB
        tokio::fs::write(&test_file, test_data)
            .await
            .context("Failed to create test file")?;
        
        println!("{} Test file created: 10 MB\n", "✅".bold());
        test_file
    };

    println!(
        "{} Note: Network simulation is not yet implemented.",
        "⚠️".bold().yellow()
    );
    println!(
        "   This demo will send the file without simulated conditions.",
    );
    println!(
        "   To simulate network conditions, use Module 9 (Network Simulator).\n"
    );

    // Send the file
    send_file(
        server,
        file_to_send,
        "127.0.0.1:8080".to_string(),
        "High".to_string(),
        true,
    )
    .await?;

    Ok(())
}
