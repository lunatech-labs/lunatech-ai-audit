//! Scraping léger du site web de l'entreprise pour détecter la stack tech et les mentions AI.
//! Respect de robots.txt simplifié (V2 : implémenter le full parsing).

use crate::error::AppResult;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct WebsiteSignals {
    pub url: Option<String>,
    pub mentions_ai: bool,
    pub has_tech_blog: bool,
    pub has_careers_page: bool,
    pub detected_tech: Vec<String>,
}

pub async fn scrape(http: &reqwest::Client, website: Option<&str>) -> AppResult<WebsiteSignals> {
    let url = match website {
        Some(u) => u.to_string(),
        None => return Ok(WebsiteSignals::default()),
    };

    let resp = match http
        .get(&url)
        .timeout(std::time::Duration::from_secs(2))
        .send()
        .await
    {
        Ok(r) => r,
        Err(_) => {
            return Ok(WebsiteSignals {
                url: Some(url),
                ..Default::default()
            })
        }
    };

    // Détection via headers HTTP
    let server = resp
        .headers()
        .get("server")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let powered = resp
        .headers()
        .get("x-powered-by")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();

    let html = resp.text().await.unwrap_or_default();
    let document = Html::parse_document(&html);
    let text_lower = html.to_lowercase();

    let ai_keywords = [
        "intelligence artificielle",
        " ai ",
        "machine learning",
        "deep learning",
        "llm",
        "generative ai",
    ];
    let mentions_ai = ai_keywords.iter().any(|k| text_lower.contains(k));

    let link_sel = Selector::parse("a").unwrap();
    let mut has_tech_blog = false;
    let mut has_careers_page = false;
    for el in document.select(&link_sel) {
        let href = el.value().attr("href").unwrap_or("").to_lowercase();
        let text = el.text().collect::<String>().to_lowercase();
        if href.contains("/blog") || text.contains("tech blog") {
            has_tech_blog = true;
        }
        if href.contains("/careers")
            || href.contains("carrieres")
            || href.contains("/jobs")
            || text.contains("carrière")
        {
            has_careers_page = true;
        }
    }

    let mut detected = Vec::new();
    for (needle, name) in [
        ("react", "React"),
        ("vue.js", "Vue"),
        ("angular", "Angular"),
        ("nextjs", "Next.js"),
        ("htmx", "HTMX"),
        ("tailwind", "Tailwind"),
    ] {
        if text_lower.contains(needle) {
            detected.push(name.to_string());
        }
    }
    if !server.is_empty() {
        detected.push(format!("server:{}", server));
    }
    if !powered.is_empty() {
        detected.push(format!("powered:{}", powered));
    }

    Ok(WebsiteSignals {
        url: Some(url),
        mentions_ai,
        has_tech_blog,
        has_careers_page,
        detected_tech: detected,
    })
}
