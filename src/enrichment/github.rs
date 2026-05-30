//! GitHub API : détection d'une organisation publique liée à l'entreprise.

use crate::{config::AppConfig, error::AppResult};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct GithubSignals {
    pub org_login: Option<String>,
    pub repos_count: u32,
    pub ai_related_repos: u32,
    pub recent_commits: bool,
    pub top_languages: Vec<String>,
}

pub async fn lookup_org(
    http: &reqwest::Client,
    config: &AppConfig,
    company_name: &str,
) -> AppResult<GithubSignals> {
    let search_url = format!("{}/search/users", config.github_api_base);
    let q = format!("{} type:org", company_name);
    let mut req = http.get(&search_url).query(&[("q", q.as_str())]);
    if let Some(token) = &config.github_token {
        req = req.header("Authorization", format!("Bearer {}", token));
    }
    req = req.header("User-Agent", "lunatech-ai-audit");

    let resp: serde_json::Value = match req.send().await {
        Ok(r) => r.json().await.unwrap_or_else(|_| serde_json::json!({})),
        Err(_) => return Ok(GithubSignals::default()),
    };

    let org = resp
        .pointer("/items/0/login")
        .and_then(|v| v.as_str())
        .map(String::from);
    let mut sig = GithubSignals {
        org_login: org.clone(),
        ..Default::default()
    };

    if let Some(login) = org {
        let repos_url = format!("{}/orgs/{}/repos", config.github_api_base, login);
        let mut req = http.get(&repos_url).query(&[("per_page", "50")]);
        if let Some(token) = &config.github_token {
            req = req.header("Authorization", format!("Bearer {}", token));
        }
        req = req.header("User-Agent", "lunatech-ai-audit");

        if let Ok(resp) = req.send().await {
            if let Ok(repos) = resp.json::<Vec<serde_json::Value>>().await {
                sig.repos_count = repos.len() as u32;
                sig.ai_related_repos = repos
                    .iter()
                    .filter(|r| {
                        let blob = format!(
                            "{} {}",
                            r.get("name").and_then(|v| v.as_str()).unwrap_or(""),
                            r.get("description").and_then(|v| v.as_str()).unwrap_or(""),
                        )
                        .to_lowercase();
                        ["ml", "ai", "llm", "data", "ia", "rag"]
                            .iter()
                            .any(|k| blob.contains(k))
                    })
                    .count() as u32;

                // recent_commits : on regarde le pushed_at du repo le plus récent
                sig.recent_commits = repos.iter().any(|r| {
                    r.get("pushed_at")
                        .and_then(|v| v.as_str())
                        .map(|s| s > "2026-01-01")
                        .unwrap_or(false)
                });

                let mut langs = std::collections::HashMap::new();
                for r in &repos {
                    if let Some(l) = r.get("language").and_then(|v| v.as_str()) {
                        *langs.entry(l.to_string()).or_insert(0u32) += 1;
                    }
                }
                let mut langs: Vec<_> = langs.into_iter().collect();
                langs.sort_by(|a, b| b.1.cmp(&a.1));
                sig.top_languages = langs.into_iter().take(3).map(|(l, _)| l).collect();
            }
        }
    }

    Ok(sig)
}
