mod justjoinit;

pub use justjoinit::JustJoinItHandler;

use rusqlite::ToSql;

use crate::web_driver::WebDriver;

#[derive(Debug, Clone)]
pub enum ApplicationStatus {
    YetToApply,
    Applied,
    WaitingForInterview,
    HomeTask,
    Rejected,
    Archived,
}

impl std::fmt::Display for ApplicationStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::YetToApply => write!(f, "yet-to-apply"),
            Self::Applied => write!(f, "applied"),
            Self::WaitingForInterview => write!(f, "waiting-for-interview"),
            Self::HomeTask => write!(f, "home-task"),
            Self::Rejected => write!(f, "rejected"),
            Self::Archived => write!(f, "archived"),
        }
    }
}

impl std::str::FromStr for ApplicationStatus {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "yet-to-apply" => Ok(Self::YetToApply),
            "applied" => Ok(Self::Applied),
            "waiting-for-interview" => Ok(Self::WaitingForInterview),
            "home-task" => Ok(Self::HomeTask),
            "rejected" => Ok(Self::Rejected),
            "archived" => Ok(Self::Archived),
            other => Err(format!("unknown status: {other}")),
        }
    }
}

impl ToSql for ApplicationStatus {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        match self {
            Self::YetToApply => Ok("yet-to-apply".into()),
            Self::Applied => Ok("applied".into()),
            Self::WaitingForInterview => Ok("waiting-for-interview".into()),
            Self::HomeTask => Ok("home-task".into()),
            Self::Rejected => Ok("rejected".into()),
            Self::Archived => Ok("archived".into()),
        }
    }
}

pub enum ApplicationLogKind {
    Created,
    StatusChange,
}

impl ToSql for ApplicationLogKind {
    fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
        match self {
            Self::Created => Ok("created".into()),
            Self::StatusChange => Ok("status-change".into()),
        }
    }
}

#[derive(Debug, Default)]
pub struct WorkMode {
    pub is_remote: bool,
    pub is_hybrid: bool,
    pub is_office: bool,
}

#[derive(Debug)]
pub struct ScrapedApplication {
    pub name: Option<String>,
    pub body: Option<String>,
    pub position: Option<String>,
    pub application_portal: String,
    pub company_name: Option<String>,
    pub company_website: Option<String>,
    pub b2b_salary: Option<String>,
    pub uop_salary: Option<String>,
    pub uz_salary: Option<String>,
    pub tags: Option<String>,
    pub work_mode: WorkMode,
    pub status_override: Option<ApplicationStatus>,
}

pub trait ApplicationHandler<'a> {
    fn new(driver: &'a WebDriver) -> Self;
    fn should_be_used(&self, url: impl Into<String>) -> bool;
    fn portal(&self) -> &'static str;
    async fn get_application_name(&self) -> anyhow::Result<Option<String>>;
    async fn get_application_body(&self) -> anyhow::Result<Option<String>>;
    async fn get_position(&self) -> anyhow::Result<Option<String>>;
    async fn get_company_name(&self) -> anyhow::Result<Option<String>>;
    async fn get_company_website(&self) -> anyhow::Result<Option<String>>;
    async fn get_b2b_salary(&self) -> anyhow::Result<Option<String>>;
    async fn get_uop_salary(&self) -> anyhow::Result<Option<String>>;
    async fn get_uz_salary(&self) -> anyhow::Result<Option<String>>;
    async fn get_tags(&self) -> anyhow::Result<Option<Vec<String>>>;
    async fn get_work_mode(&self) -> anyhow::Result<Option<WorkMode>>;

    async fn scrape_application(self) -> ScrapedApplication
    where
        Self: Sized,
    {
        let (
            name,
            body,
            position,
            company_name,
            company_website,
            b2b_salary,
            uop_salary,
            uz_salary,
            tags,
            work_mode,
        ) = tokio::join!(
            self.get_application_name(),
            self.get_application_body(),
            self.get_position(),
            self.get_company_name(),
            self.get_company_website(),
            self.get_b2b_salary(),
            self.get_uop_salary(),
            self.get_uz_salary(),
            self.get_tags(),
            self.get_work_mode(),
        );

        ScrapedApplication {
            name: name.unwrap_or(None),
            body: body.unwrap_or(None),
            position: position.unwrap_or(None),
            application_portal: self.portal().into(),
            company_name: company_name.unwrap_or(None),
            company_website: company_website.unwrap_or(None),
            b2b_salary: b2b_salary.unwrap_or(None),
            uop_salary: uop_salary.unwrap_or(None),
            uz_salary: uz_salary.unwrap_or(None),
            tags: tags
                .unwrap_or(None)
                .and_then(|t| serde_json::to_string(&t).ok()),
            work_mode: work_mode.unwrap_or(None).unwrap_or_default(),
            status_override: None,
        }
    }
}
