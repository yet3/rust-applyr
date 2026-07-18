mod cli;
mod config;
mod db;
mod display;
mod handler;
mod web_driver;

use anyhow::{Result, bail};
use clap::Parser;
use tokio::signal::unix::{SignalKind, signal};

use crate::{
    cli::{Cli, Commands},
    config::Config,
    db::Db,
    handler::{ApplicationHandler, ApplicationStatus, JustJoinItHandler},
    web_driver::WebDriver,
};

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    if let Commands::Init = &cli.command {
        let path = Config::path().expect("could not determine config path");
        if path.exists() {
            bail!("config already exists at {}", path.display());
        }
        Config::default().save()?;
        println!("config created at {}", path.display());
        return Ok(());
    }

    let config = Config::load();
    let mut db = Db::new(&config.db_path())?;

    match cli.command {
        Commands::Add {
            url,
            applied,
            force,
        } => {
            let driver = WebDriver::new(&config.obscura_binary());

            let result = tokio::select! {
                r = add_application(&driver, &mut db, &url, applied, force) => r,
                r = shutdown() => r,
            };

            if let Err(e) = driver.quit().await {
                eprintln!("warning: failed to quit driver cleanly: {e}");
            }
            result?
        }
        Commands::Apply { application_id } => {
            db.apply(application_id)?;
            let app = db.get_application(application_id)?;
            display::print_applications(&[app]);
        }
        Commands::Reject { application_id } => {
            db.reject(application_id)?;
            let app = db.get_application(application_id)?;
            display::print_applications(&[app]);
        }
        Commands::Archive { application_id } => {
            db.change_status(application_id, ApplicationStatus::Archived)?;
            let app = db.get_application(application_id)?;
            display::print_applications(&[app]);
        }
        Commands::Show { application_id } => {
            let app = db.get_application(application_id)?;
            display::print_application(&app);
        }
        Commands::List { status } => {
            let apps = match &status {
                Some(s) => db.get_applications(&[s.clone()])?,
                None => db.get_all_applications()?,
            };
            display::print_applications(&apps);
        }
        Commands::Init => unreachable!(),
    }

    Ok(())
}

async fn add_application(
    driver: &WebDriver,
    db: &mut Db,
    url: &str,
    applied: bool,
    force: bool,
) -> Result<()> {
    driver.launch(Some(url.to_string())).await?;

    let handlers = [JustJoinItHandler::new(&driver)];

    for handler in handlers {
        if handler.should_be_used(url) {
            let app = handler.scrape_application().await;

            let similar = db.find_similar_applications(
                app.company_name.as_deref().unwrap_or(""),
                &app.company_website,
                &app.position,
                url,
            )?;

            if !similar.is_empty() && !force {
                display::print_duplicate_warning(&app, &similar);
                println!();
                bail!("similar applications found, use --force to add anyway");
            }

            let app_id = db.insert_application(app, url)?;
            if applied {
                db.apply(app_id)?;
            }
            let app = db.get_application(app_id)?;
            display::print_applications(&[app]);
            return Ok(());
        }
    }

    bail!("no handler found for URL: {url}");
}

async fn shutdown() -> Result<()> {
    let ctrl_c = tokio::signal::ctrl_c();
    let terminate = async {
        signal(SignalKind::terminate())?.recv().await;
        anyhow::Ok(())
    };

    tokio::select! {
        r = ctrl_c => r?,
        r = terminate => r?,
    }
    Ok(())
}
