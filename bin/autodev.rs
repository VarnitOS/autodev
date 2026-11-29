use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "autodev", version = "2.0.0", about = "Autonomous coding system for Claude Code")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Init {
        repo: Option<PathBuf>,
        #[arg(long)]
        ci: bool,
    },
    Plan {
        description: Option<String>,
    },
    Run {
        #[arg(long, short = 'n')]
        max_iterations: Option<u32>,
        #[arg(long)]
        until_milestone: bool,
        #[arg(long)]
        parallel: bool,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        cost_model: Option<String>,
    },
    Status,
    SetupNotifications,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let cwd = std::env::current_dir()?;

    match cli.command {
        Commands::Init { repo, ci } => {
            let path = repo.unwrap_or(cwd);
            autodev::commands::init::cmd_init(&path, ci)?;
        }
        Commands::Plan { description } => {
            autodev::commands::plan::cmd_plan(description, &cwd)?;
        }
        Commands::Run { max_iterations, until_milestone, parallel, dry_run, cost_model } => {
            let args = autodev::commands::run::RunArgs {
                max_iterations, until_milestone, parallel, dry_run, cost_model,
            };
            autodev::commands::run::cmd_run(args, &cwd).await?;
        }
        Commands::Status => {
            autodev::commands::status::cmd_status(&cwd)?;
        }
        Commands::SetupNotifications => {
            autodev::commands::setup_notify::cmd_setup_notifications(&cwd)?;
        }
    }
    Ok(())
}
