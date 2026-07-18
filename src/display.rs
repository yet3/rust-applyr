use crate::db::Application;
use crate::handler::ScrapedApplication;

fn terminal_width() -> usize {
    terminal_size::terminal_size()
        .map(|(w, _)| w.0 as usize)
        .unwrap_or(80)
}

pub fn print_applications(apps: &[Application]) {
    if apps.is_empty() {
        println!("No applications found.");
        return;
    }

    let total_width = terminal_width();

    let id_w = 6;
    let status_w = 20;
    let work_w = 16;
    let portal_w = 14;
    let fixed = id_w + 2 + status_w + 2 + work_w + 2 + portal_w + 2;
    let remaining = total_width.saturating_sub(fixed);
    let company_w = (remaining * 3 / 7).max(12);
    let position_w = remaining.saturating_sub(company_w + 2).max(12);

    println!("Applications ({}):", apps.len());
    println!(
        "{:<id_w$}  {:<company_w$}  {:<position_w$}  {:<status_w$}  {:<work_w$}  {:<portal_w$}",
        "ID", "Company", "Position", "Status", "Work Mode", "Portal",
    );
    println!(
        "{:-<id_w$}  {:-<company_w$}  {:-<position_w$}  {:-<status_w$}  {:-<work_w$}  {:-<portal_w$}",
        "", "", "", "", "", "",
    );

    for app in apps {
        println!(
            "{:<id_w$}  {:<company_w$}  {:<position_w$}  {:<status_w$}  {:<work_w$}  {:<portal_w$}",
            app.id,
            truncate(&app.company_name, company_w),
            truncate(&app.position, position_w),
            truncate(&app.status.to_string(), status_w),
            work_mode_label(app),
            truncate(&app.application_portal, portal_w),
        );
    }
}

pub fn print_application(app: &Application) {
    let w = 20;

    println!("{:<w$} {}", "ID:", app.id);
    println!("{:<w$} {}", "Name:", app.name);
    println!("{:<w$} {}", "Company:", app.company_name);
    println!("{:<w$} {}", "Position:", app.position);
    println!("{:<w$} {}", "URL:", app.url);
    println!("{:<w$} {}", "Status:", app.status);
    println!("{:<w$} {}", "Portal:", app.application_portal);
    println!("{:<w$} {}", "Work Mode:", work_mode_label(app));
    println!("{:<w$} {}", "Company Website:", opt(&app.company_website));
    println!("{:<w$} {}", "B2B Salary:", opt(&app.b2b_salary));
    println!("{:<w$} {}", "UoP Salary:", opt(&app.uop_salary));
    println!("{:<w$} {}", "UZ Salary:", opt(&app.uz_salary));
    println!("{:<w$} {}", "Tags:", opt(&app.tags));
    println!();
    println!("{}", app.body);
}

fn truncate(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = 0;
    for (i, _) in s.char_indices() {
        if i + 3 >= max {
            break;
        }
        end = i;
    }
    let end = s[end..]
        .char_indices()
        .nth(1)
        .map(|(i, _)| i)
        .unwrap_or(end);
    format!("{}...", &s[..end])
}

fn opt(val: &Option<String>) -> &str {
    val.as_deref().unwrap_or("-")
}

fn work_mode_label(app: &Application) -> &'static str {
    match (app.is_remote, app.is_hybrid, app.is_office) {
        (true, false, false) => "remote",
        (false, true, false) => "hybrid",
        (false, false, true) => "office",
        (true, true, false) => "remote/hybrid",
        (true, false, true) => "remote/office",
        (false, true, true) => "hybrid/office",
        (true, true, true) => "remote/hybrid/office",
        (false, false, false) => "-",
    }
}

fn scraped_work_mode_label(app: &ScrapedApplication) -> &'static str {
    match (
        app.work_mode.is_remote,
        app.work_mode.is_hybrid,
        app.work_mode.is_office,
    ) {
        (true, false, false) => "remote",
        (false, true, false) => "hybrid",
        (false, false, true) => "office",
        (true, true, false) => "remote/hybrid",
        (true, false, true) => "remote/office",
        (false, true, true) => "hybrid/office",
        (true, true, true) => "remote/hybrid/office",
        (false, false, false) => "-",
    }
}

pub fn print_duplicate_warning(new_app: &ScrapedApplication, existing: &[Application]) {
    println!("--- Similar applications already exist ---\n");

    println!("New application:");
    println!("  {:<20} {}", "Company:", opt(&new_app.company_name));
    println!("  {:<20} {}", "Position:", opt(&new_app.position));
    println!(
        "  {:<20} {}",
        "Company Website:",
        opt(&new_app.company_website)
    );
    println!(
        "  {:<20} {}",
        "Work Mode:",
        scraped_work_mode_label(new_app)
    );

    println!();
    print_applications(existing);
}
