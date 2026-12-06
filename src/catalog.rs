//! Built-in and user-subscribed GitHub repositories.

use std::sync::RwLock;

pub struct RepoInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub bundle: &'static str,
    pub slug: &'static str,
    pub tagline: &'static str,
    pub summary: &'static str,
}

const BUILTIN: &[RepoInfo] = &[
    RepoInfo {
        id: "appvault",
        name: "AppVault",
        bundle: "AppVault",
        slug: "zdx8/AppVault",
        tagline: "macOS 应用保险箱",
        summary: "在加密 APFS 保险箱内隔离并锁定敏感 macOS 应用。",
    },
    RepoInfo {
        id: "gituplauncher",
        name: "Gitup Launcher",
        bundle: "Gitup Launcher",
        slug: "zdx8/GitupLauncher",
        tagline: "GitHub Releases macOS 应用启动器",
        summary: "一个窗口集中订阅、安装、更新、卸载与打开 GitHub Releases 应用。",
    },
    RepoInfo {
        id: "netscope",
        name: "NetScope",
        bundle: "NetScope",
        slug: "zdx8/NetScope",
        tagline: "菜单栏上的应用级流量监控",
        summary: "直接在菜单栏查看当前占用网络带宽的应用与实时速率。",
    },
];

static LIVE: RwLock<Vec<&'static RepoInfo>> = RwLock::new(Vec::new());

pub fn init_builtin() {
    let mut live = LIVE.write().unwrap_or_else(|e| e.into_inner());
    if live.is_empty() {
        live.extend(BUILTIN.iter());
    }
}

pub fn repos() -> Vec<&'static RepoInfo> {
    LIVE.read().map(|v| v.clone()).unwrap_or_default()
}

pub fn is_builtin(slug: &str) -> bool {
    BUILTIN.iter().any(|r| r.slug == slug)
}

fn reduce_to_slug(input: &str) -> String {
    let mut s = input.trim();
    for lead in [
        "https://www.github.com/",
        "http://www.github.com/",
        "https://github.com/",
        "http://github.com/",
        "git@github.com:",
        "github.com/",
    ] {
        if let Some(rest) = s.strip_prefix(lead) {
            s = rest;
            break;
        }
    }
    let s = s.split(['?', '#']).next().unwrap_or(s).trim().trim_end_matches('/');
    let s = s.strip_suffix(".git").unwrap_or(s).trim_end_matches('/');
    let parts: Vec<&str> = s.split('/').filter(|p| !p.trim().is_empty()).collect();
    if parts.len() >= 2 {
        format!("{}/{}", parts[0].trim(), parts[1].trim())
    } else {
        s.to_string()
    }
}

pub fn lookup(input: &str) -> Option<usize> {
    let slug = reduce_to_slug(input);
    repos().iter().position(|r| r.slug.eq_ignore_ascii_case(&slug))
}

pub fn add_custom(input: &str) -> Result<usize, String> {
    if input.trim().is_empty() {
        return Err("请输入仓库地址，格式如 owner/repo".to_string());
    }
    let slug = reduce_to_slug(input);
    let Some((owner, repo)) = slug.split_once('/') else {
        return Err("仓库地址应为 owner/repo 或 GitHub 链接".to_string());
    };
    let ok = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    if owner.is_empty() || repo.is_empty() || repo.contains('/') || !owner.chars().all(ok) || !repo.chars().all(ok) {
        return Err("仓库地址应为 owner/repo 或 GitHub 链接".to_string());
    }
    if repos().iter().any(|r| r.slug.eq_ignore_ascii_case(&slug)) {
        return Err("该仓库已经在订阅列表中".to_string());
    }
    let name_str = repo
        .trim_end_matches("-macOS")
        .trim_end_matches("-macos")
        .trim_end_matches("-MacOS")
        .to_string();
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let id = leak(slug.clone());
    let name = leak(name_str);
    let info: &'static RepoInfo = Box::leak(Box::new(RepoInfo {
        id,
        name,
        bundle: name,
        slug: id,
        tagline: leak(format!("由 {owner} 订阅的 GitHub 仓库")),
        summary: id,
    }));
    let mut live = LIVE.write().unwrap_or_else(|e| e.into_inner());
    live.push(info);
    Ok(live.len() - 1)
}

pub fn remove_custom(slug: &str) {
    LIVE.write().unwrap_or_else(|e| e.into_inner()).retain(|r| r.slug != slug);
}

pub fn tile_color(id: &str) -> (u8, u8, u8) {
    let mut hash: u32 = 0x811c_9dc5;
    for b in id.bytes() {
        hash = (hash ^ b as u32).wrapping_mul(0x0100_0193);
    }
    hash ^= hash >> 15;
    let h = (hash % 360) as f32;
    let (s, v) = (0.62f32, 0.74f32);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match h as u32 / 60 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let u = |f: f32| ((f + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (u(r), u(g), u(b))
}
