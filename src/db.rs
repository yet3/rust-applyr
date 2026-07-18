use anyhow::Result;
use rusqlite::{Connection, Row};

use serde_json::json;

use crate::handler::{ApplicationLogKind, ApplicationStatus, ScrapedApplication};

pub struct Application {
    pub id: i64,
    pub name: String,
    pub status: ApplicationStatus,
    pub body: String,
    pub url: String,
    pub position: String,
    pub application_portal: String,
    pub company_name: String,
    pub company_website: Option<String>,
    pub b2b_salary: Option<String>,
    pub uop_salary: Option<String>,
    pub uz_salary: Option<String>,
    pub tags: Option<String>,
    pub is_remote: bool,
    pub is_hybrid: bool,
    pub is_office: bool,
}

pub struct Db {
    conn: Connection,
}

impl Db {
    pub fn new(path: &str) -> Result<Self> {
        let conn = Connection::open(path)?;

        let mut db = Self { conn };

        db.setup()?;

        Ok(db)
    }

    fn setup(&mut self) -> Result<()> {
        self.conn.execute_batch(include_str!("schema.sql"))?;
        Ok(())
    }

    pub fn insert_application(&mut self, app: ScrapedApplication, url: &str) -> Result<i64> {
        let tx = self.conn.transaction()?;

        tx.execute(
            "INSERT INTO applications (name, body, url, position, application_portal, company_name, company_website, b2b_salary, uop_salary, uz_salary, status, tags, is_remote, is_hybrid, is_office)
             VALUES (:name, :body, :url, :position, :application_portal, :company_name, :company_website, :b2b_salary, :uop_salary, :uz_salary, :status, :tags, :is_remote, :is_hybrid, :is_office)",
            rusqlite::named_params! {
                ":name": app.name,
                ":body": app.body,
                ":url": url,
                ":position": app.position,
                ":application_portal": app.application_portal,
                ":company_name": app.company_name,
                ":company_website": app.company_website,
                ":b2b_salary": app.b2b_salary,
                ":uop_salary": app.uop_salary,
                ":uz_salary": app.uz_salary,
                ":status": app.status_override.unwrap_or(ApplicationStatus::YetToApply),
                ":tags": app.tags,
                ":is_remote": app.work_mode.is_remote,
                ":is_hybrid": app.work_mode.is_hybrid,
                ":is_office": app.work_mode.is_office,
            },
        )?;
        let application_id = tx.last_insert_rowid();

        tx.execute(
            "INSERT INTO application_logs (application_id, action, detail) VALUES (:application_id, :action, NULL)",
            rusqlite::named_params! {
                ":application_id": application_id,
                ":action": ApplicationLogKind::Created,
            },
        )?;
        tx.commit()?;
        Ok(application_id)
    }

    pub fn change_status(&mut self, app_id: i64, new_status: ApplicationStatus) -> Result<()> {
        let tx = self.conn.transaction()?;

        tx.execute(
            "UPDATE applications SET status = :status WHERE id = :id",
            rusqlite::named_params! {
                ":id": app_id,
                ":status": new_status,
            },
        )?;

        let detail = json!({ "new_status": new_status.to_string() }).to_string();

        tx.execute(
            "INSERT INTO application_logs (application_id, action, detail) VALUES (:application_id, :action, :detail)",
            rusqlite::named_params! {
                ":application_id": app_id,
                ":action": ApplicationLogKind::StatusChange,
                ":detail": detail,
            },
        )?;

        tx.commit()?;
        Ok(())
    }

    pub fn apply(&mut self, app_id: i64) -> Result<()> {
        let tx = self.conn.transaction()?;

        tx.execute(
            "UPDATE applications SET status = :status, applied_at = strftime('%s', 'now') WHERE id = :id",
            rusqlite::named_params! {
                ":id": app_id,
                ":status": ApplicationStatus::Applied,
            },
        )?;

        let detail = json!({ "new_status": ApplicationStatus::Applied.to_string() }).to_string();

        tx.execute(
            "INSERT INTO application_logs (application_id, action, detail) VALUES (:application_id, :action, :detail)",
            rusqlite::named_params! {
                ":application_id": app_id,
                ":action": ApplicationLogKind::StatusChange,
                ":detail": detail,
            },
        )?;

        tx.commit()?;
        Ok(())
    }

    pub fn reject(&mut self, app_id: i64) -> Result<()> {
        let tx = self.conn.transaction()?;

        tx.execute(
            "UPDATE applications SET status = :status, rejected_at = strftime('%s', 'now') WHERE id = :id",
            rusqlite::named_params! {
                ":id": app_id,
                ":status": ApplicationStatus::Rejected,
            },
        )?;

        let detail = json!({ "new_status": ApplicationStatus::Rejected.to_string() }).to_string();

        tx.execute(
            "INSERT INTO application_logs (application_id, action, detail) VALUES (:application_id, :action, :detail)",
            rusqlite::named_params! {
                ":application_id": app_id,
                ":action": ApplicationLogKind::StatusChange,
                ":detail": detail,
            },
        )?;

        tx.commit()?;
        Ok(())
    }

    pub fn get_all_applications(&mut self) -> Result<Vec<Application>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, status, body, url, position, application_portal, company_name, company_website, b2b_salary, uop_salary, uz_salary, tags, is_remote, is_hybrid, is_office FROM applications ORDER BY created_at DESC",
        )?;

        let rows = stmt
            .query_map((), |row| Self::row_to_application(row))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn get_applications(&mut self, statuses: &[ApplicationStatus]) -> Result<Vec<Application>> {
        let mut sql = String::from(
            "SELECT id, name, status, body, url, position, application_portal, company_name, company_website, b2b_salary, uop_salary, uz_salary, tags, is_remote, is_hybrid, is_office FROM applications",
        );

        let placeholders = vec!["?"; statuses.len()].join(", ");
        sql.push_str(&format!(
            " WHERE status IN ({placeholders}) ORDER BY created_at DESC"
        ));

        let mut stmt = self.conn.prepare(&sql)?;

        let rows = stmt
            .query_map(
                rusqlite::params_from_iter(statuses.iter().map(|s| s.to_string())),
                |row| Self::row_to_application(row),
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn get_application(&mut self, app_id: i64) -> Result<Application> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, status, body, url, position, application_portal, company_name, company_website, b2b_salary, uop_salary, uz_salary, tags, is_remote, is_hybrid, is_office FROM applications WHERE id = ?1",
        )?;

        let app = stmt.query_row([app_id], |row| Self::row_to_application(row))?;
        Ok(app)
    }

    pub fn find_similar_applications(
        &mut self,
        company_name: &str,
        company_website: &Option<String>,
        position: &Option<String>,
        url: &str,
    ) -> Result<Vec<Application>> {
        let mut conditions: Vec<String> = Vec::new();
        let mut params: Vec<Box<dyn rusqlite::types::ToSql>> = Vec::new();

        if !url.is_empty() {
            conditions.push("lower(url) = lower(?1)".into());
            params.push(Box::new(url.to_string()));
        }

        if !company_name.is_empty() {
            let idx = params.len() + 1;
            conditions.push(format!("lower(company_name) = lower(?{idx})"));
            params.push(Box::new(company_name.to_string()));
        }

        if let Some(pos) = position {
            if !pos.is_empty() {
                let idx = params.len() + 1;
                conditions.push(format!("lower(position) = lower(?{idx})"));
                params.push(Box::new(pos.clone()));
            }
        }

        if let Some(website) = company_website {
            if !website.is_empty() {
                let idx = params.len() + 1;
                conditions.push(format!("lower(company_website) = lower(?{idx})"));
                params.push(Box::new(website.clone()));
            }
        }

        if conditions.is_empty() {
            return Ok(Vec::new());
        }

        let where_clause = conditions.join(" OR ");
        let sql = format!(
            "SELECT id, name, status, body, url, position, application_portal, company_name, company_website, b2b_salary, uop_salary, uz_salary, tags, is_remote, is_hybrid, is_office FROM applications WHERE {where_clause} ORDER BY created_at DESC"
        );

        let mut stmt = self.conn.prepare(&sql)?;
        let param_refs: Vec<&dyn rusqlite::types::ToSql> =
            params.iter().map(|p| p.as_ref()).collect();
        let rows = stmt
            .query_map(param_refs.as_slice(), |row| Self::row_to_application(row))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    fn row_to_application(row: &Row<'_>) -> rusqlite::Result<Application> {
        let status_str: String = row.get(2)?;
        Ok(Application {
            id: row.get(0)?,
            name: row.get(1)?,
            status: status_str.parse().unwrap_or(ApplicationStatus::YetToApply),
            body: row.get(3)?,
            url: row.get(4)?,
            position: row.get(5)?,
            application_portal: row.get(6)?,
            company_name: row.get(7)?,
            company_website: row.get(8)?,
            b2b_salary: row.get(9)?,
            uop_salary: row.get(10)?,
            uz_salary: row.get(11)?,
            tags: row.get(12)?,
            is_remote: row.get::<_, i32>(13)? != 0,
            is_hybrid: row.get::<_, i32>(14)? != 0,
            is_office: row.get::<_, i32>(15)? != 0,
        })
    }
}
