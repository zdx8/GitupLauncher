//! GitHub Releases client: ETag conditional requests, system proxy resolution,
//! strict API-host token isolation, and asset streaming downloads.

use serde_json::Value;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub const UA: &str = concat!("GitupLauncher/", env!("CARGO_PKG_VERSION"));

struct CachedAgent {
    proxy: Option<String>,
    checked_at: Instant,
    agent: ureq::Agent,
    no_redir: ureq::Agent,
}

static AGENT: Mutex<Option<CachedAgent>> = Mutex::new(None);

fn parse_system_proxy(output: &str) -> Option<String> {
    let (mut https_on, mut https_host, mut https_port) = (false, String::new(), String::new());
    let (mut http_on, mut http_host, mut http_port) = (false, String::new(), String::new());
    let (mut socks_on, mut socks_host, mut socks_port) = (false, String::new(), String::new());
    for line in output.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "HTTPSEnable" => https_on = v == "1",
            "HTTPSProxy" => https_host = v.to_string(),
            "HTTPSPort" => https_port = v.to_string(),
            "HTTPEnable" => http_on = v == "1",
            "HTTPProxy" => http_host = v.to_string(),
            "HTTPPort" => http_port = v.to_string(),
            "SOCKSEnable" => socks_on = v == "1",
            "SOCKSProxy" => socks_host = v.to_string(),
            "SOCKSPort" => socks_port = v.to_string(),
            _ => {}
        }
    }
    if https_on && !https_host.is_empty() && !https_port.is_empty() {
        Some(format!("http://{https_host}:{https_port}"))
    } else if http_on && !http_host.is_empty() && !http_port.is_empty() {
        Some(format!("http://{http_host}:{http_port}"))
    } else if socks_on && !socks_host.is_empty() && !socks_port.is_empty() {
        Some(format!("socks5://{socks_host}:{socks_port}"))
    } else {
        None
    }
}

fn resolve_proxy() -> Option<String> {
    for key in ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY", "all_proxy"] {
        if let Ok(val) = std::env::var(key) {
            let t = val.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    #[cfg(target_os = "macos")]
    if let Ok(out) = std::process::Command::new("/usr/sbin/scutil").arg("--proxy").output() {
        if out.status.success() {
            if let Some(p) = parse_system_proxy(&String::from_utf8_lossy(&out.stdout)) {
                return Some(p);
            }
        }
    }
    None
}

fn build_agent(proxy: Option<&str>, redirects: Option<u32>) -> ureq::Agent {
    let mut b = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(30));
    if let Some(r) = redirects {
        b = b.redirects(r);
    }
    if let Some(p) = proxy {
        if let Ok(parsed) = ureq::Proxy::new(p) {
            b = b.proxy(parsed);
        }
    } else {
        b = b.try_proxy_from_env(true);
    }
    b.build()
}

fn agents() -> (ureq::Agent, ureq::Agent) {
    let mut guard = AGENT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(c) = guard.as_ref().filter(|c| c.checked_at.elapsed() < Duration::from_secs(5)) {
        return (c.agent.clone(), c.no_redir.clone());
    }
    let proxy = resolve_proxy();
    if let Some(c) = guard.as_mut().filter(|c| c.proxy == proxy) {
        c.checked_at = Instant::now();
        return (c.agent.clone(), c.no_redir.clone());
    }
    let fresh = build_agent(proxy.as_deref(), None);
    let no_redir = build_agent(proxy.as_deref(), Some(0));
    *guard = Some(CachedAgent { proxy, checked_at: Instant::now(), agent: fresh.clone(), no_redir: no_redir.clone() });
    (fresh, no_redir)
}

fn agent() -> ureq::Agent {
    agents().0
}

fn effective_token(token: Option<&str>) -> Option<String> {
    token
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| std::env::var("GITHUB_TOKEN").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    Zip,
    Dmg,
}

#[derive(Clone)]
pub struct MacAsset {
    pub name: String,
    pub url: String,
    pub browser_url: String,
    pub size: u64,
    pub kind: AssetKind,
}

#[derive(Clone)]
pub struct ReleaseInfo {
    pub tag: String,
    pub published: String,
    pub html_url: String,
    pub body: String,
    pub asset: Option<MacAsset>,
}

pub enum ReleaseFetch {
    Fresh { info: ReleaseInfo, etag: Option<String> },
    NotModified,
}

pub fn to_json(rel: &ReleaseInfo) -> Value {
    let asset = rel.asset.as_ref().map(|a| serde_json::json!({
        "name": a.name,
        "url": a.url,
        "browser": a.browser_url,
        "size": a.size,
        "kind": if a.kind == AssetKind::Dmg { "dmg" } else { "zip" },
    }));
    serde_json::json!({
        "tag": rel.tag,
        "published": rel.published,
        "html_url": rel.html_url,
        "body": rel.body,
        "asset": asset,
    })
}

pub fn from_json(v: &Value) -> Option<ReleaseInfo> {
    let tag = v["tag"].as_str()?.to_string();
    let asset = v.get("asset").and_then(|a| {
        let url = a["url"].as_str()?.to_string();
        let browser_url = a["browser"].as_str().filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| url.clone());
        Some(MacAsset {
            name: a["name"].as_str()?.to_string(),
            url,
            browser_url,
            size: a["size"].as_u64().unwrap_or(0),
            kind: if a["kind"].as_str() == Some("dmg") { AssetKind::Dmg } else { AssetKind::Zip },
        })
    });
    Some(ReleaseInfo {
        tag,
        published: v["published"].as_str().unwrap_or("").to_string(),
        html_url: v["html_url"].as_str().unwrap_or("").to_string(),
        body: v["body"].as_str().unwrap_or("").to_string(),
        asset,
    })
}

fn score_mac_asset(lower: &str, kind: AssetKind) -> i32 {
    const SKIP: &[&str] = &[
        "windows", "linux", "android", "sha256", "checksum", ".txt", ".json", ".sig",
        ".exe", ".msi", ".apk", ".deb", ".rpm", ".appimage", ".part",
    ];
    if SKIP.iter().any(|k| lower.contains(k)) {
        return -1;
    }
    let has_arm = lower.contains("arm64") || lower.contains("aarch64");
    let has_intel = ["x86_64", "amd64", "_x64", "-x64", ".x64", "x64."].iter().any(|k| lower.contains(k));
    let universal = lower.contains("universal");
    let intel_only = has_intel && !has_arm && !universal;
    let mut score = if has_arm && !has_intel {
        40
    } else if universal {
        30
    } else if ["macos", "darwin", "-mac", "_mac", ".mac"].iter().any(|k| lower.contains(k)) || lower.starts_with("mac") {
        20
    } else if kind == AssetKind::Dmg {
        15
    } else {
        0
    };
    if intel_only {
        score = 1;
    }
    if lower.contains("homebrew") || lower.contains("-mini-") || lower.contains("_mini_") {
        score -= 10;
    }
    if kind == AssetKind::Zip {
        score += 5;
    }
    score
}

fn pick_mac_asset(assets: &[Value]) -> Option<MacAsset> {
    let mut best: Option<(i32, MacAsset)> = None;
    for a in assets {
        let Some(name) = a["name"].as_str() else { continue };
        let lower = name.to_lowercase();
        let kind = if lower.ends_with(".zip") { AssetKind::Zip } else if lower.ends_with(".dmg") { AssetKind::Dmg } else { continue };
        let score = score_mac_asset(&lower, kind);
        let browser_url = a["browser_download_url"].as_str().unwrap_or_default();
        if score < 0 || browser_url.is_empty() {
            continue;
        }
        let api_url = a["url"].as_str().unwrap_or_default();
        let url = if api_url.is_empty() { browser_url } else { api_url }.to_string();
        if best.as_ref().is_none_or(|(s, _)| score > *s) {
            best = Some((score, MacAsset {
                name: name.to_string(),
                url,
                browser_url: browser_url.to_string(),
                size: a["size"].as_u64().unwrap_or(0),
                kind,
            }));
        }
    }
    best.map(|(_, a)| a)
}

fn pick_latest_release(candidates: Vec<ReleaseInfo>) -> Option<ReleaseInfo> {
    candidates
        .iter()
        .filter_map(|info| crate::version::parse_version(&info.tag).map(|v| (v, info)))
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, info)| info.clone())
        .or_else(|| candidates.into_iter().next())
}

fn api_get(url: &str, etag: Option<&str>, token: Option<&str>, timeout_secs: u64) -> Result<ureq::Response, String> {
    let mut req = agent()
        .get(url)
        .set("User-Agent", UA)
        .set("Accept", "application/vnd.github+json");
    if let Some(t) = effective_token(token) {
        req = req.set("Authorization", &format!("Bearer {t}"));
    }
    if let Some(tag) = etag.map(str::trim).filter(|s| !s.is_empty()) {
        req = req.set("If-None-Match", tag);
    }
    req.timeout(Duration::from_secs(timeout_secs)).call().map_err(|e| match e {
        ureq::Error::Status(404, _) => "仓库不存在".to_string(),
        ureq::Error::Status(401, _) => "GitHub Token 无效，请在设置中检查".to_string(),
        ureq::Error::Status(403, _) => "GitHub API 限流，请在设置中配置 Token 或稍后再试".to_string(),
        other => format!("{other}"),
    })
}

fn releases_json(slug: &str, etag: Option<&str>, token: Option<&str>) -> Result<Option<(Vec<Value>, Option<String>)>, String> {
    let url = format!("https://api.github.com/repos/{slug}/releases?per_page=30");
    let resp = api_get(&url, etag, token, 30)?;
    if resp.status() == 304 {
        return Ok(None);
    }
    let new_etag = resp.header("ETag").map(str::to_string);
    let v: Value = resp.into_json().map_err(|e| format!("GitHub 返回了无法解析的内容: {e}"))?;
    let arr = v.as_array().ok_or_else(|| "GitHub 返回了意外的内容".to_string())?;
    if arr.is_empty() {
        return Err("该仓库还没有发布任何版本".to_string());
    }
    Ok(Some((arr.clone(), new_etag)))
}

fn release_from_json(rel: &Value, include_pre: bool) -> Option<ReleaseInfo> {
    if rel["draft"].as_bool().unwrap_or(true) || (rel["prerelease"].as_bool().unwrap_or(false) && !include_pre) {
        return None;
    }
    let tag = rel["tag_name"].as_str().filter(|s| !s.is_empty())?;
    Some(ReleaseInfo {
        tag: tag.to_string(),
        published: rel["published_at"].as_str().unwrap_or("").to_string(),
        html_url: rel["html_url"].as_str().unwrap_or_default().to_string(),
        body: rel["body"].as_str().unwrap_or("").to_string(),
        asset: rel["assets"].as_array().and_then(|a| pick_mac_asset(a)),
    })
}

pub fn fetch_latest_release(slug: &str, include_pre: bool, etag: Option<&str>, token: Option<&str>) -> Result<ReleaseFetch, String> {
    let Some((arr, new_etag)) = releases_json(slug, etag, token)? else {
        return Ok(ReleaseFetch::NotModified);
    };
    let candidates: Vec<ReleaseInfo> = arr
        .iter()
        .filter_map(|rel| release_from_json(rel, include_pre))
        .filter(|info| info.asset.is_some())
        .collect();
    let info = pick_latest_release(candidates).ok_or_else(|| "最新的发布里没有 macOS 安装包".to_string())?;
    Ok(ReleaseFetch::Fresh { info, etag: new_etag })
}

pub fn fetch_release_list(slug: &str, include_pre: bool, token: Option<&str>) -> Result<Vec<ReleaseInfo>, String> {
    let Some((arr, _)) = releases_json(slug, None, token)? else {
        return Err("没有获取到版本列表".to_string());
    };
    let list: Vec<ReleaseInfo> = arr.iter().filter_map(|rel| release_from_json(rel, include_pre)).collect();
    if list.is_empty() {
        return Err("该仓库还没有发布任何版本".to_string());
    }
    Ok(list)
}

pub fn fetch_repo_description(slug: &str, token: Option<&str>) -> Option<String> {
    let resp = api_get(&format!("https://api.github.com/repos/{slug}"), None, token, 20).ok()?;
    let v: Value = resp.into_json().ok()?;
    Some(v["description"].as_str()?.trim().to_string())
}

pub fn changelog_lines(body: &str) -> Vec<String> {
    let bullets: Vec<String> = body
        .lines()
        .filter_map(|line| {
            let t = line.trim();
            let text = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("· "))?;
            let clean = text.replace("**", "").trim().to_string();
            (!clean.is_empty() && !clean.starts_with('[')).then_some(clean)
        })
        .collect();
    if !bullets.is_empty() {
        return bullets;
    }
    body.lines()
        .map(|l| l.trim().replace("**", ""))
        .filter(|t| t.len() >= 4 && !t.starts_with('#') && !t.starts_with('|') && !t.starts_with('-'))
        .take(4)
        .collect()
}

pub fn download_file(
    urls: &[String],
    dest: &Path,
    token: Option<&str>,
    cancel: &AtomicBool,
    progress: impl Fn(u64, u64),
) -> Result<(), String> {
    let mut last = "没有可用的下载地址".to_string();
    for url in urls {
        match download_one(url, dest, token, cancel, &progress) {
            Ok(()) => return Ok(()),
            Err(e) if e == "cancelled" => return Err(e),
            Err(e) => last = e,
        }
    }
    Err(last)
}

fn download_one(
    url: &str,
    dest: &Path,
    token: Option<&str>,
    cancel: &AtomicBool,
    progress: &impl Fn(u64, u64),
) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("拒绝使用非 HTTPS 下载地址".to_string());
    }
    let resp = if url.starts_with("https://api.github.com/") {
        let (follow, no_redir) = agents();
        let mut req = no_redir.get(url).set("User-Agent", UA).set("Accept", "application/octet-stream");
        if let Some(t) = effective_token(token) {
            req = req.set("Authorization", &format!("Bearer {t}"));
        }
        let first = req.call().map_err(|e| format!("{e}"))?;
        if (300..400).contains(&first.status()) {
            let loc = first.header("Location").ok_or_else(|| "下载重定向缺少目标地址".to_string())?.to_string();
            if !loc.starts_with("https://") {
                return Err("拒绝重定向至非 HTTPS 地址".to_string());
            }
            follow.get(&loc).set("User-Agent", UA).set("Accept", "application/octet-stream").call().map_err(|e| format!("{e}"))?
        } else {
            first
        }
    } else {
        agent().get(url).set("User-Agent", UA).set("Accept", "application/octet-stream").call().map_err(|e| format!("{e}"))?
    };
    let total: u64 = resp.header("Content-Length").and_then(|s| s.parse().ok()).unwrap_or(0);
    let mut reader = resp.into_reader();
    let mut buf = vec![0u8; 256 * 1024];
    let mut file = std::fs::File::create(dest).map_err(|e| format!("无法写入临时文件: {e}"))?;
    let mut done: u64 = 0;
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = std::fs::remove_file(dest);
            return Err("cancelled".to_string());
        }
        let n = reader.read(&mut buf).map_err(|e| format!("下载中断: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| format!("无法写入临时文件: {e}"))?;
        done += n as u64;
        progress(done, total);
    }
    file.flush().map_err(|e| format!("{e}"))?;
    if total > 0 && done != total {
        let _ = std::fs::remove_file(dest);
        return Err("下载不完整".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn asset(name: &str) -> Value {
        json!({
            "name": name,
            "url": format!("https://api.example/{name}"),
            "browser_download_url": format!("https://example/{name}"),
            "size": 1u64,
        })
    }

    #[test]
    fn picks_arm64_over_x64() {
        let a = vec![asset("App-macos-x86_64.dmg"), asset("App-macos-arm64.dmg")];
        assert_eq!(pick_mac_asset(&a).unwrap().name, "App-macos-arm64.dmg");
    }

    #[test]
    fn picks_aarch64_over_x64() {
        let a = vec![asset("HotDownloader_2.2.0_x64.dmg"), asset("HotDownloader_2.2.0_aarch64.dmg")];
        assert_eq!(pick_mac_asset(&a).unwrap().name, "HotDownloader_2.2.0_aarch64.dmg");
    }

    #[test]
    fn bare_dmg_counts() {
        let a = vec![asset("UTM.dmg"), asset("UTM.ipa")];
        assert_eq!(pick_mac_asset(&a).unwrap().name, "UTM.dmg");
    }

    #[test]
    fn latest_prefers_versioned_tag() {
        let mk = |tag: &str, name: &str| ReleaseInfo {
            tag: tag.into(),
            published: String::new(),
            html_url: String::new(),
            body: String::new(),
            asset: Some(MacAsset {
                name: name.into(),
                url: String::new(),
                browser_url: String::new(),
                size: 1,
                kind: AssetKind::Dmg,
            }),
        };
        let best = pick_latest_release(vec![mk("side-tag", "A.dmg"), mk("v5.0.4", "B.dmg")]).unwrap();
        assert_eq!(best.tag, "v5.0.4");
    }

    #[test]
    fn latest_prefers_newer_prerelease_core() {
        let mk = |tag: &str, name: &str| ReleaseInfo {
            tag: tag.into(),
            published: String::new(),
            html_url: String::new(),
            body: String::new(),
            asset: Some(MacAsset {
                name: name.into(),
                url: String::new(),
                browser_url: String::new(),
                size: 1,
                kind: AssetKind::Dmg,
            }),
        };
        let best = pick_latest_release(vec![mk("v5.0.5-beta.5", "Tools_beta.dmg"), mk("v5.0.4", "Tools_5.0.4.dmg")]).unwrap();
        assert_eq!(best.tag, "v5.0.5-beta.5");
    }
}
