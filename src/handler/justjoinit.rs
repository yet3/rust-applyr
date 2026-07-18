use anyhow::Result;
use scraper::{Element, ElementRef, Selector};

use crate::{handler::WorkMode, web_driver::WebDriver};

use super::ApplicationHandler;

pub struct JustJoinItHandler<'a> {
    driver: &'a WebDriver,
}

impl JustJoinItHandler<'_> {
    async fn get_salary_by_label(&self, label: &str) -> Option<String> {
        let parent = self.driver.get_parent_by_text("Salary").await.ok()??;

        let target = parent.select(&Selector::parse("*").ok()?).find(|el| {
            el.children().filter(|n| n.value().is_element()).count() == 0
                && el.text().collect::<String>().contains(label)
        });

        target
            .and_then(|el| el.prev_sibling_element())
            .map(|el| el.text().collect::<String>())
    }
}

impl<'a> ApplicationHandler<'a> for JustJoinItHandler<'a> {
    fn new(driver: &'a WebDriver) -> Self {
        Self { driver }
    }

    fn should_be_used(&self, url: impl Into<String>) -> bool {
        url.into().contains("justjoin.it")
    }

    fn portal(&self) -> &'static str {
        "justjoin.it"
    }

    async fn get_application_name(&self) -> Result<Option<String>> {
        Ok(self.driver.title().await?)
    }

    async fn get_application_body(&self) -> Result<Option<String>> {
        let resp = self
            .driver
            .query_element(".MuiBox-root .mui-n1fnon")
            .await?;
        Ok(resp.and_then(|r| htmd::convert(&r.html()).ok()))
    }

    async fn get_position(&self) -> Result<Option<String>> {
        self.driver
            .query_element_text(".MuiStack-root.mui-12fglbe > h1")
            .await
    }

    async fn get_company_name(&self) -> Result<Option<String>> {
        self.driver.query_element_text("h2.MuiBox-root").await
    }

    async fn get_company_website(&self) -> Result<Option<String>> {
        Ok(None)
    }

    async fn get_b2b_salary(&self) -> Result<Option<String>> {
        Ok(self.get_salary_by_label("B2B").await)
    }

    async fn get_uop_salary(&self) -> Result<Option<String>> {
        Ok(self.get_salary_by_label("Permanent").await)
    }

    async fn get_uz_salary(&self) -> Result<Option<String>> {
        Ok(None)
    }

    async fn get_tags(&self) -> Result<Option<Vec<String>>> {
        let Some(parent) = self.driver.get_parent_by_text("Tech stack").await? else {
            return Ok(None);
        };

        let selector = Selector::parse("ul > div.MuiBox-root h4")
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        let items: Vec<ElementRef> = parent.select(&selector).collect();

        Ok(Some(
            items
                .iter()
                .map(|el| el.text().collect::<String>())
                .collect(),
        ))
    }

    async fn get_work_mode(&self) -> Result<Option<WorkMode>> {
        let is_remote = self.driver.get_parent_by_text("Remote").await?.is_some();
        let is_hybrid = self.driver.get_parent_by_text("Hybrid").await?.is_some();
        let is_office = self.driver.get_parent_by_text("Office").await?.is_some();

        Ok((is_remote || is_hybrid || is_office).then(|| WorkMode {
            is_remote,
            is_hybrid,
            is_office,
        }))
    }
}
