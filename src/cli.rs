use clap::{Parser, Subcommand};

use crate::handler::ApplicationStatus;

#[derive(Parser)]
#[command(name = "applyr", about = "Track job applications")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Add a new job application from a URL
    Add {
        url: String,
        #[arg(short, long)]
        applied: bool,
        #[arg(short, long)]
        force: bool,
    },
    /// Mark an application as applied
    Apply {
        application_id: i64,
    },
    /// Mark an application as rejected
    Reject {
        application_id: i64,
    },
    /// Archive an application
    Archive {
        application_id: i64,
    },
    /// Show details of an application
    Show {
        application_id: i64,
    },
    /// List all applications, optionally filtered by status
    List {
        #[arg(short, long)]
        status: Option<ApplicationStatus>,
    },
    /// Create the default config file
    Init,
}
