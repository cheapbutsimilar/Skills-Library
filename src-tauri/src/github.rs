//! GitHub URL에서 스킬 내려받기. URL 읽기·ZIP 풀기·검사는 core(`skillslib_core::github`)가 하고,
//! 여기서는 `codeload.github.com`에서 ZIP을 받아요. 업데이터와 같은 reqwest·rustls를 써요.

use serde_json::Value;
use skillslib_core::github::{self, GhUrl};
use skillslib_core::security::GitHubMeta;
use skillslib_core::tr;
use std::path::{Path, PathBuf};
use std::time::Duration;

const MAX_BYTES: usize = 200 * 1024 * 1024;

pub struct Fetched {
    /// 스킬 폴더를 찾을 곳 (임시 폴더 안)
    pub root: PathBuf,
    pub label: String,
}

async fn download(client: &reqwest::Client, url: &str) -> Result<Option<Vec<u8>>, String> {
    let res = client.get(url).send().await.map_err(|e| tr!("GitHub에 연결하지 못했어요 — {e}", "Could not reach GitHub — {e}"))?;
    let code = res.status();
    if code == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !code.is_success() {
        let c = code.as_u16();
        return Err(tr!("GitHub가 {c} 오류를 돌려줬어요", "GitHub returned error {c}"));
    }
    if res.content_length().is_some_and(|n| n as usize > MAX_BYTES) {
        return Err(tr!("저장소가 너무 커요 (200MB까지) — 스킬 폴더 주소를 붙여 넣어 주세요", "The repository is too large (200 MB max) — paste the skill folder URL instead"));
    }
    let bytes = res.bytes().await.map_err(|e| tr!("내려받지 못했어요 — {e}", "Download failed — {e}"))?;
    if bytes.len() > MAX_BYTES {
        return Err(tr!("저장소가 너무 커요 (200MB까지) — 스킬 폴더 주소를 붙여 넣어 주세요", "The repository is too large (200 MB max) — paste the skill folder URL instead"));
    }
    Ok(Some(bytes.to_vec()))
}

/// URL의 저장소(또는 하위 폴더)를 `tmp` 아래에 풀어요.
pub async fn fetch(url: &str, tmp: &Path) -> Result<Fetched, String> {
    let gh: GhUrl = github::parse_url(url)?;
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    let client = reqwest::Client::builder()
        .user_agent(concat!("skills-library/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|e| e.to_string())?;
    let mut repo_found = false;
    for c in gh.candidates() {
        let Some(bytes) = download(&client, &gh.zip_url(&c.reference)).await? else { continue };
        repo_found = true;
        let dest = tmp.join(format!("gh-{}", skillslib_core::fsutil::now_ms()));
        match github::extract_subdir(&bytes, &c.subpath, &dest, &gh.repo)? {
            Some(root) => return Ok(Fetched { root, label: gh.label() }),
            None => {
                let _ = std::fs::remove_dir_all(&dest);
            }
        }
    }
    Err(if repo_found {
        tr!("저장소에서 그 폴더를 찾지 못했어요", "That folder was not found in the repository")
    } else {
        tr!(
            "저장소나 브랜치를 찾지 못했어요 — 공개 저장소인지, 주소가 맞는지 확인해 주세요",
            "Repository or branch not found — check the URL and that the repository is public"
        )
    })
}

/// `Link: <…&page=123>; rel="last"`에서 마지막 페이지 번호 (= 한 페이지에 하나씩일 때의 전체 개수).
fn last_page(link: &str) -> Option<u64> {
    let part = link.split(',').find(|p| p.contains("rel=\"last\""))?;
    let url = part.split('>').next()?;
    let at = url.rfind("?page=").or_else(|| url.rfind("&page="))?;
    let digits: String = url[at + 6..].chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// GitHub API의 `license` 값 → 라이선스 이름. `null`이면 "없다고 확인됨"(`Some(None)`)이에요.
fn license_of(repo: &Value) -> Option<Option<String>> {
    let l = repo.get("license")?;
    if l.is_null() {
        return Some(None);
    }
    let spdx = l.get("spdx_id").and_then(Value::as_str).filter(|s| !s.is_empty() && *s != "NOASSERTION");
    let name = l.get("name").and_then(Value::as_str).filter(|s| !s.is_empty());
    Some(Some(spdx.or(name).unwrap_or("other").to_string()))
}

fn meta_from(repo: &Value, full_name: &str) -> GitHubMeta {
    let text = |k: &str| repo.get(k).and_then(Value::as_str).map(str::to_string);
    let flag = |k: &str| repo.get(k).and_then(Value::as_bool);
    let num = |k: &str| repo.get(k).and_then(Value::as_u64);
    GitHubMeta {
        full_name: text("full_name").unwrap_or_else(|| full_name.to_string()),
        created_at: text("created_at"),
        pushed_at: text("pushed_at"),
        stars: num("stargazers_count"),
        forks: num("forks_count"),
        is_fork: flag("fork"),
        archived: flag("archived"),
        disabled: flag("disabled"),
        license: license_of(repo),
        commit_count: None,
        owner_type: repo.get("owner").and_then(|o| o.get("type")).and_then(Value::as_str).map(str::to_string),
        owner_created_at: None,
        default_branch: text("default_branch"),
    }
}

/// 저장소의 평판 정보(만든 날, 별, 커밋 수, 소유자 계정 나이…)를 GitHub API에서 받아요.
/// 보안 검사의 평판 신호 엔진이 써요. 못 받으면(오프라인, 요청 한도) `None` — 그 엔진만 건너뛰어요.
pub async fn fetch_meta(url: &str) -> Option<GitHubMeta> {
    let gh: GhUrl = github::parse_url(url).ok()?;
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
    let client = reqwest::Client::builder()
        .user_agent(concat!("skills-library/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(6))
        .timeout(Duration::from_secs(10))
        .build()
        .ok()?;
    let api = format!("https://api.github.com/repos/{}/{}", gh.owner, gh.repo);
    let get = |u: String| client.get(u).header("Accept", "application/vnd.github+json").send();
    let res = get(api.clone()).await.ok()?;
    if !res.status().is_success() {
        return None;
    }
    let repo: Value = serde_json::from_slice(&res.bytes().await.ok()?).ok()?;
    let mut meta = meta_from(&repo, &format!("{}/{}", gh.owner, gh.repo));
    // 커밋 수: 한 페이지에 하나씩 달라고 하면 마지막 페이지 번호가 곧 개수예요.
    if let Ok(res) = get(format!("{api}/commits?per_page=1")).await {
        if res.status().is_success() {
            let link = res.headers().get("link").and_then(|v| v.to_str().ok()).map(str::to_string);
            let body: Option<Value> = res.bytes().await.ok().and_then(|b| serde_json::from_slice(&b).ok());
            meta.commit_count = link
                .as_deref()
                .and_then(last_page)
                .or_else(|| body.and_then(|v| v.as_array().map(|a| a.len() as u64)));
        }
    }
    if let Some(login) = repo.get("owner").and_then(|o| o.get("login")).and_then(Value::as_str) {
        if let Ok(res) = get(format!("https://api.github.com/users/{login}")).await {
            if res.status().is_success() {
                let user: Option<Value> = res.bytes().await.ok().and_then(|b| serde_json::from_slice(&b).ok());
                meta.owner_created_at =
                    user.and_then(|u| u.get("created_at").and_then(Value::as_str).map(str::to_string));
            }
        }
    }
    Some(meta)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_commit_count_from_the_link_header() {
        let link = "<https://api.github.com/repositories/1/commits?per_page=1&page=2>; rel=\"next\", <https://api.github.com/repositories/1/commits?per_page=1&page=640>; rel=\"last\"";
        assert_eq!(last_page(link), Some(640));
        assert_eq!(last_page("<https://api.github.com/x?page=7>; rel=\"last\""), Some(7));
        assert_eq!(last_page("<https://api.github.com/x?per_page=1&page=2>; rel=\"next\""), None);
    }

    #[test]
    fn maps_the_repository_api_response() {
        let repo: Value = serde_json::json!({
            "full_name": "acme/tool", "created_at": "2024-01-02T03:04:05Z", "pushed_at": "2026-05-29T00:00:00Z",
            "stargazers_count": 1200, "forks_count": 80, "fork": false, "archived": false, "disabled": false,
            "license": { "spdx_id": "MIT", "name": "MIT License" }, "default_branch": "main",
            "owner": { "login": "acme", "type": "Organization" }
        });
        let m = meta_from(&repo, "x/y");
        assert_eq!(m.full_name, "acme/tool");
        assert_eq!(m.stars, Some(1200));
        assert_eq!(m.is_fork, Some(false));
        assert_eq!(m.license, Some(Some("MIT".into())));
        assert_eq!(m.owner_type.as_deref(), Some("Organization"));
        // 라이선스가 null이면 "없다고 확인됨", 필드가 없으면 "모름", SPDX가 없으면 이름을 써요.
        assert_eq!(license_of(&serde_json::json!({ "license": null })), Some(None));
        assert_eq!(license_of(&serde_json::json!({})), None);
        assert_eq!(
            license_of(&serde_json::json!({ "license": { "spdx_id": "NOASSERTION", "name": "Custom" } })),
            Some(Some("Custom".into()))
        );
        assert_eq!(license_of(&serde_json::json!({ "license": { "spdx_id": "NOASSERTION" } })), Some(Some("other".into())));
    }
}
