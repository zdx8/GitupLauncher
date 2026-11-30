//! The GitHub repositories this launcher looks after.
//!
//! Each entry says where the repo lives, what the app bundle inside its
//! release is called once it is installed, and what the app does.
//! Versions, dates and download links are all fetched live from the
//! GitHub Releases API at run time, so nothing here goes stale.

/// One line of the feature list the detail page shows.
pub struct Feature {
    pub title: &'static str,
    pub desc: &'static str,
}

/// One repository the launcher manages.
pub struct RepoInfo {
    /// The id used inside the program.
    pub id: &'static str,
    /// The name shown on the card.
    pub name: &'static str,
    /// The name of the `.app` bundle once it sits in /Applications —
    /// not always the same as the repo or the display name.
    pub bundle: &'static str,
    /// `owner/repo` on GitHub.
    pub slug: &'static str,
    /// The short Chinese line under the name.
    pub tagline: &'static str,
    /// The English description on the card.
    pub summary: &'static str,
    /// The repository's own website, when it has one.
    pub website: Option<&'static str>,
    /// The four cards the detail page lists under 功能特性.
    pub features: &'static [Feature],
    /// The colour of the name's last word and the version.
    pub bright: (u8, u8, u8),
}

/// The built-in repositories, in the order the launcher starts with.
const BUILTIN: &[RepoInfo] = &[
    RepoInfo {
        id: "appvault",
        name: "AppVault",
        bundle: "AppVault",
        slug: "zdx8/AppVault",
        tagline: "macOS 应用保险箱",
        summary: "Protect and lock sensitive macOS apps inside an encrypted APFS vault.",
        website: None,
        features: &[
            Feature { title: "AES-256 加密保险箱", desc: "基于 macOS 原生 APFS 稀疏捆绑包与私有挂载点，不进 Spotlight 索引。" },
            Feature { title: "Touch ID 快速解锁", desc: "钥匙串生物识别封装，指纹一触解锁，免输冗长口令。" },
            Feature { title: "自动重锁保护", desc: "应用退出、休眠、锁屏、空闲超时或快捷键 ⌃⌥⌘L 自动重新上锁。" },
            Feature { title: "纯原生零依赖", desc: "Swift + SwiftUI 原生实现，菜单栏常驻，关闭窗口自动隐藏 Dock。" },
        ],
        bright: (0x74, 0xAA, 0xFF),
    },
    RepoInfo {
        id: "gituplauncher",
        name: "Gitup Launcher",
        bundle: "Gitup Launcher",
        slug: "zdx8/GitupLauncher",
        tagline: "GitHub Releases macOS 应用启动器",
        summary: "Install, update and launch GitHub Releases macOS apps from one window.",
        website: None,
        features: &[
            Feature { title: "免拖 DMG 一键安装", desc: "自动识别 arm64 / universal 资产，后台解包挂载，失败自动回滚。" },
            Feature { title: "多仓库统一追踪", desc: "实时读取 GitHub Releases 版本与日志，支持一键全部更新与历史回滚。" },
            Feature { title: "启动器自动更新", desc: "后台静默下载新版本并校验签名，退出后安全替换并自动重启。" },
            Feature { title: "纯 Rust 原生轻量", desc: "ETag 缓存省配额，自动跟随系统代理与深浅色外观，零遥测。" },
        ],
        bright: (0x4A, 0xD9, 0x8D),
    },
    RepoInfo {
        id: "netscope",
        name: "NetScope",
        bundle: "NetScope",
        slug: "zdx8/NetScope",
        tagline: "菜单栏上的应用级流量监控",
        summary: "See which app is using your network, right from the menu bar.",
        website: None,
        features: &[
            Feature { title: "菜单栏双行速率", desc: "网络图标加上下行两行实时速率，趋势图右键可选。" },
            Feature { title: "按应用统计", desc: "点开就知道刚才到底是谁在偷偷跑流量。" },
            Feature { title: "灵活的刷新间隔", desc: "采样通道随刷新设置同步重建，不闪退、不卡主线程。" },
            Feature { title: "原生轻量", desc: "SwiftUI 原生实现，菜单栏常驻，开箱即用。" },
        ],
        bright: (0x5F, 0xD0, 0xEE),
    },
];

use std::sync::RwLock;

/// The repositories the launcher manages right now: the built-in ones,
/// plus whatever the person has added. Adding or removing only changes
/// this list; the built-in entries themselves never move.
static LIVE: RwLock<Vec<&'static RepoInfo>> = RwLock::new(Vec::new());

/// Fill the live list with the built-in repositories. Called once at
/// start-up, after the settings have been read.
pub fn init_builtin() {
    let mut live = LIVE.write().unwrap_or_else(|e| e.into_inner());
    if live.is_empty() {
        live.extend(BUILTIN.iter());
    }
}

/// The repositories the launcher manages right now, in display order.
pub fn repos() -> Vec<&'static RepoInfo> {
    LIVE.read().map(|v| v.clone()).unwrap_or_default()
}

/// Whether a slug belongs to one of the built-in repositories.
pub fn is_builtin(slug: &str) -> bool {
    BUILTIN.iter().any(|r| r.slug == slug)
}

/// Everything a pasted repository address can be reduced to `owner/repo`:
/// a full URL, a clone URL, a URL with a deeper path such as `/releases`,
/// trailing slashes, a `.git` suffix, query strings.
fn reduce_to_slug(input: &str) -> String {
    let mut s = input.trim().to_string();
    for lead in [
        "https://www.github.com/",
        "http://www.github.com/",
        "https://github.com/",
        "http://github.com/",
        "https://gitee.com/",
        "git@github.com:",
        "github.com/",
    ] {
        if let Some(rest) = s.strip_prefix(lead) {
            s = rest.to_string();
            break;
        }
    }
    // A pasted address may carry a query or a fragment.
    let cut = s
        .char_indices()
        .find(|(_, c)| *c == '?' || *c == '#')
        .map(|(i, _)| i);
    if let Some(i) = cut {
        s.truncate(i);
    }
    s = s.trim().trim_end_matches('/').to_string();
    if let Some(rest) = s.strip_suffix(".git") {
        s = rest.trim_end_matches('/').to_string();
    }
    // A deeper path (`/tree/main`, `/releases`, `/issues`) is dropped: the
    // first two pieces are the repository itself.
    let parts: Vec<&str> = s.split('/').filter(|p| !p.trim().is_empty()).collect();
    if parts.len() >= 2 {
        format!("{}/{}", parts[0].trim(), parts[1].trim())
    } else {
        s
    }
}

/// Where a pasted address sits in the live list, if it is there at all.
/// The address is reduced the same way `add_custom` reduces it, so a full
/// URL, a `/releases` deep link and a bare `owner/repo` all find the same
/// entry.
pub fn lookup(input: &str) -> Option<usize> {
    let slug = reduce_to_slug(input);
    repos()
        .iter()
        .position(|r| r.slug.eq_ignore_ascii_case(&slug))
}

/// Check that something typed in looks like `owner/repo` and is not
/// already being managed.
fn check_new_slug(slug: &str) -> Result<String, String> {
    if slug.trim().is_empty() {
        return Err("请输入仓库地址，格式如 owner/repo".to_string());
    }
    let slug = reduce_to_slug(slug);
    let Some((owner, repo)) = slug.split_once('/') else {
        return Err("仓库地址应为 owner/repo 或 GitHub 链接".to_string());
    };
    let ok_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    if owner.is_empty() || repo.is_empty() || repo.contains('/')
        || !owner.chars().all(ok_char) || !repo.chars().all(ok_char)
    {
        return Err("仓库地址应为 owner/repo 或 GitHub 链接".to_string());
    }
    if repos()
        .iter()
        .any(|r| r.slug.eq_ignore_ascii_case(&slug))
    {
        return Err("该仓库已经在订阅列表中".to_string());
    }
    Ok(slug)
}

/// Add a repository the person typed in. Its card is built by the same
/// rules the built-in ones follow: the display name is the repo name
/// without a `-macOS` suffix, the app bundle is that same name, and the
/// release data fills in the version, date and download.
pub fn add_custom(slug: &str) -> Result<usize, String> {
    let slug = check_new_slug(slug)?;
    let info: &'static RepoInfo = Box::leak(Box::new(custom_info(&slug)));
    let mut live = LIVE.write().unwrap_or_else(|e| e.into_inner());
    live.push(info);
    Ok(live.len() - 1)
}

/// Remove a repository the person added. Built-ins stay.
pub fn remove_custom(slug: &str) {
    let mut live = LIVE.write().unwrap_or_else(|e| e.into_inner());
    live.retain(|r| r.slug != slug);
}

/// Build an entry for a repository that was not compiled in.
fn custom_info(slug: &str) -> RepoInfo {
    let mut parts = slug.splitn(2, '/');
    let owner = parts.next().unwrap_or("github");
    let repo = parts.next().unwrap_or(slug);
    let name = repo
        .trim_end_matches("-macOS")
        .trim_end_matches("-macos")
        .trim_end_matches("-MacOS")
        .to_string();
    // The boxes are leaked for the process's lifetime, which is exactly
    // how long the live list can point at them.
    let leaker = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let id = leaker(slug.to_string());
    let name = leaker(name);
    let bundle = name;
    let slug_static = leaker(slug.to_string());
    let tagline = leaker(format!("由 {} 订阅的 GitHub 仓库", owner));
    let summary = leaker(slug.to_string());
    let (r, g, b) = tile_color(id);
    RepoInfo {
        id,
        name,
        bundle,
        slug: slug_static,
        tagline,
        summary,
        website: None,
        features: &[],
        bright: (r, g, b),
    }
}

/// The repository's owner, uppercased for the little badge on the card.
pub fn owner_of(slug: &str) -> &str {
    slug.split('/').next().unwrap_or("GITUP")
}

/// The tile's background for an app whose own icon is not on this Mac —
/// a colour drawn from its id, so each app gets its own without anyone
/// choosing it by hand. The same id always answers the same colour, so
/// tiles do not jump around between launches.
pub fn tile_color(id: &str) -> (u8, u8, u8) {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in id.bytes() {
        hash ^= byte as u32;
        hash = hash.wrapping_mul(0x0100_0193);
    }
    // Spread the bits so short ids still cover the wheel.
    hash ^= hash >> 15;
    let hue = (hash % 360) as f32;
    hsv_to_rgb(hue, 0.62, 0.74)
}

/// HSV in, sRGB out; the value kept down a little so a white letter
/// stays readable on top.
fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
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
    let to_u8 = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (to_u8(r), to_u8(g), to_u8(b))
}
