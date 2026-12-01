//! The local side: what is installed, opening it, and putting a fresh
//! download into the configured install directory.
//!
//! Uses macOS built-in tools (`PlistBuddy`, `ditto`, `hdiutil`, `sips`,
//! `osascript`). Each installation runs in its own isolated temp directory
//! so concurrent downloads/installs never collide.

use crate::github::AssetKind;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static INSTALL_SEQ: AtomicU64 = AtomicU64::new(1);

/// Run a command and hand back its stdout, or its stderr as the error.
fn run(cmd: &mut Command) -> Result<String, String> {
    let out = cmd
        .output()
        .map_err(|e| format!("无法运行 {}: {e}", cmd.get_program().to_string_lossy()))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Run a command with a hard wall-clock timeout so a hung helper can never
/// block a worker or UI thread indefinitely.
fn run_with_timeout(cmd: &mut Command, timeout: std::time::Duration) -> Result<String, String> {
    use std::process::Stdio;
    let prog = cmd.get_program().to_string_lossy().to_string();
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("无法运行 {prog}: {e}"))?;
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let out = child
                    .wait_with_output()
                    .map_err(|e| format!("等待 {prog} 失败: {e}"))?;
                if out.status.success() {
                    return Ok(String::from_utf8_lossy(&out.stdout).trim().to_string());
                } else {
                    return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
                }
            }
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!("{prog} 执行超时"));
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            Err(e) => return Err(format!("检查 {prog} 状态失败: {e}")),
        }
    }
}

/// Expand a leading `~` or `~/` in a user-configured path.
pub fn expand_install_dir(install_dir: &str) -> PathBuf {
    let trimmed = install_dir.trim();
    if trimmed.is_empty() {
        return PathBuf::from("/Applications");
    }
    if let Ok(home) = std::env::var("HOME") {
        if trimmed == "~" {
            return PathBuf::from(home);
        }
        if let Some(rest) = trimmed.strip_prefix("~/") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(trimmed)
}

/// Where app bundles are looked for: configured install dir first, then
/// `/Applications` and `~/Applications` (deduplicated).
fn app_dirs(install_dir: &str) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut push_unique = |p: PathBuf| {
        if !dirs.iter().any(|d| d == &p) {
            dirs.push(p);
        }
    };
    push_unique(expand_install_dir(install_dir));
    push_unique(PathBuf::from("/Applications"));
    if let Ok(home) = std::env::var("HOME") {
        let dir = PathBuf::from(home).join("Applications");
        if dir.is_dir() {
            push_unique(dir);
        }
    }
    dirs
}

/// Gently ask a running app to quit before replacing or moving it to the Bin.
/// Passes the bundle name via `argv` so quotes, backslashes, or newlines can
/// never break AppleScript syntax, and bounds the wait with a short timeout
/// so an unresponsive app or confirmation dialog cannot hang.
fn quit_running_app(bundle: &str) {
    if bundle.is_empty() {
        return;
    }
    let ok = run_with_timeout(
        Command::new("osascript").args([
            "-e",
            "on run argv",
            "-e",
            "set appName to item 1 of argv",
            "-e",
            "if application appName is running then tell application appName to quit",
            "-e",
            "end run",
            "--",
            bundle,
        ]),
        std::time::Duration::from_secs(3),
    )
    .is_ok();
    if ok {
        std::thread::sleep(std::time::Duration::from_millis(350));
    }
}

/// Letters and digits only, lowercased — used to compare bundle names that
/// differ only by spaces, hyphens or case (`Snow Shot` ↔ `snow-shot`).
fn normalize_bundle_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn plist_string(plist: &Path, key: &str) -> Option<String> {
    let v = run(Command::new("/usr/libexec/PlistBuddy")
        .arg("-c")
        .arg(format!("Print :{key}"))
        .arg(plist))
    .ok()?;
    if v.is_empty() {
        None
    } else {
        Some(v)
    }
}

fn version_from_plist(plist: &Path) -> Option<String> {
    for key in ["CFBundleShortVersionString", "CFBundleVersion"] {
        if let Some(v) = plist_string(plist, key) {
            return Some(v);
        }
    }
    None
}

/// An installed `.app` resolved from an expected bundle name (and optional
/// `owner/repo` slug, which helps pick the right app when names diverged —
/// e.g. subscription `Antigravity-Manager` → `Antigravity Tools.app`).
#[derive(Clone, Debug)]
pub struct ResolvedApp {
    pub path: PathBuf,
    /// Folder stem without `.app`.
    pub stem: String,
}

/// Locate `<bundle>.app` under the install directories. Exact match first, then
/// case / punctuation-insensitive name match, then a slug-aware scan of
/// Info.plist identity fields.
pub fn resolve_app(bundle: &str, install_dir: &str, slug: Option<&str>) -> Option<ResolvedApp> {
    if bundle.is_empty() {
        return None;
    }
    for dir in app_dirs(install_dir) {
        let exact = dir.join(format!("{bundle}.app"));
        if exact.join("Contents/Info.plist").exists() {
            return Some(ResolvedApp {
                path: exact,
                stem: bundle.to_string(),
            });
        }
    }

    let want = normalize_bundle_key(bundle);
    if want.is_empty() {
        return None;
    }
    let owner_key = slug
        .and_then(|s| s.split_once('/'))
        .map(|(o, _)| normalize_bundle_key(o))
        .filter(|s| !s.is_empty());
    let repo_key = slug
        .and_then(|s| s.split_once('/'))
        .map(|(_, r)| {
            let r = r
                .trim_end_matches("-macOS")
                .trim_end_matches("-macos")
                .trim_end_matches("-MacOS");
            normalize_bundle_key(r)
        })
        .filter(|s| !s.is_empty());

    let mut best: Option<(i32, ResolvedApp)> = None;
    for dir in app_dirs(install_dir) {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("app") {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let plist = path.join("Contents/Info.plist");
            if !plist.exists() {
                continue;
            }
            let stem_key = normalize_bundle_key(stem);
            let name = plist_string(&plist, "CFBundleName").unwrap_or_default();
            let display = plist_string(&plist, "CFBundleDisplayName").unwrap_or_default();
            let ident = plist_string(&plist, "CFBundleIdentifier")
                .unwrap_or_default()
                .to_ascii_lowercase();
            let name_key = normalize_bundle_key(&name);
            let display_key = normalize_bundle_key(&display);

            let common_prefix = |a: &str, b: &str| -> usize {
                a.chars()
                    .zip(b.chars())
                    .take_while(|(x, y)| x == y)
                    .count()
            };

            let mut score = 0i32;
            if stem_key == want || name_key == want || display_key == want {
                score = 100;
            } else {
                let overlap = common_prefix(&stem_key, &want)
                    .max(common_prefix(&name_key, &want))
                    .max(common_prefix(&display_key, &want));
                // Shared product prefix (`Antigravity…`), but not a full match.
                if overlap >= 8 {
                    score = 40 + overlap as i32;
                }
            }
            if let Some(repo) = repo_key.as_ref() {
                if stem_key.contains(repo.as_str())
                    || name_key.contains(repo.as_str())
                    || display_key.contains(repo.as_str())
                {
                    score = score.max(80);
                }
            }
            // Owner in the bundle id is the strongest signal for custom
            // subscriptions whose folder was renamed (Manager → Tools).
            if let Some(owner) = owner_key.as_ref() {
                if ident.contains(owner) {
                    score += 50;
                } else if score < 100 {
                    // A same-named unrelated app (e.g. Google Antigravity)
                    // must not beat the publisher's own build.
                    score -= 60;
                }
            }

            if score < 55 {
                continue;
            }
            let candidate = ResolvedApp {
                path: path.clone(),
                stem: stem.to_string(),
            };
            if best.as_ref().is_none_or(|(s, _)| score > *s) {
                best = Some((score, candidate));
            }
        }
    }
    best.map(|(_, app)| app)
}

/// The version of the installed app matching `bundle` (with optional slug hint).
pub fn installed_version(bundle: &str, install_dir: &str) -> Option<String> {
    installed_version_for(bundle, install_dir, None)
}

/// Like [`installed_version`], but uses `owner/repo` to disambiguate renames.
pub fn installed_version_for(
    bundle: &str,
    install_dir: &str,
    slug: Option<&str>,
) -> Option<String> {
    let app = resolve_app(bundle, install_dir, slug)?;
    version_from_plist(&app.path.join("Contents/Info.plist"))
}

/// Resolve and, when the on-disk stem differs from `bundle`, return that stem
/// so the caller can record a `bundle_overrides` entry.
pub fn discover_bundle_stem(bundle: &str, install_dir: &str, slug: &str) -> Option<String> {
    let app = resolve_app(bundle, install_dir, Some(slug))?;
    if app.stem != bundle {
        Some(app.stem)
    } else {
        None
    }
}

/// Open the installed app, by path first and by name as a fallback. `slug`
/// disambiguates renamed bundles.
pub fn open_app_for(bundle: &str, install_dir: &str, slug: Option<&str>) -> Result<(), String> {
    let timeout = std::time::Duration::from_secs(3);
    if let Some(app) = resolve_app(bundle, install_dir, slug) {
        return run_with_timeout(Command::new("open").arg(&app.path), timeout).map(|_| ());
    }
    run_with_timeout(Command::new("open").args(["-a", bundle]), timeout).map(|_| ())
}

/// Reveal the installed `.app` bundle in Finder (`open -R`).
pub fn reveal_in_finder_for(
    bundle: &str,
    install_dir: &str,
    slug: Option<&str>,
) -> Result<(), String> {
    let Some(app) = resolve_app(bundle, install_dir, slug) else {
        return Err("没有在本机找到该应用".to_string());
    };
    let timeout = std::time::Duration::from_secs(3);
    run_with_timeout(Command::new("open").arg("-R").arg(&app.path), timeout).map(|_| ())
}

/// Move the installed `<bundle>.app` to the Bin, using `slug` to disambiguate
/// renamed bundles.
pub fn uninstall_app_for(
    bundle: &str,
    install_dir: &str,
    slug: Option<&str>,
) -> Result<(), String> {
    let Some(app) = resolve_app(bundle, install_dir, slug) else {
        return Err("没有在本机找到该应用".to_string());
    };
    trash_app_at(&app.path)
}

/// Move one `.app` bundle to the Bin via Cocoa's `NSFileManager` rather than
/// Finder AppleEvents, avoiding Automation TCC prompts and Finder hangs.
fn trash_app_at(app: &Path) -> Result<(), String> {
    let stem = app
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("app");
    quit_running_app(stem);
    trash_via_nsfilemanager(app)
}

#[cfg(target_os = "macos")]
fn trash_via_nsfilemanager(path: &Path) -> Result<(), String> {
    use std::ffi::{c_char, c_void, CStr, CString};
    use std::os::unix::ffi::OsStrExt;

    #[repr(transparent)]
    #[derive(Clone, Copy)]
    struct Id(*mut c_void);

    #[repr(transparent)]
    #[derive(Clone, Copy)]
    struct Sel(*mut c_void);

    #[link(name = "Foundation", kind = "framework")]
    extern "C" {}

    extern "C" {
        fn objc_getClass(name: *const c_char) -> Id;
        fn sel_registerName(name: *const c_char) -> Sel;
        fn objc_msgSend();
    }

    let c_path = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| "应用路径包含无效字符".to_string())?;

    unsafe {
        let msg_cls_sel: unsafe extern "C" fn(Id, Sel) -> Id =
            std::mem::transmute(objc_msgSend as *const ());
        let msg_str_from_utf8: unsafe extern "C" fn(Id, Sel, *const c_char) -> Id =
            std::mem::transmute(objc_msgSend as *const ());
        let msg_file_url: unsafe extern "C" fn(Id, Sel, Id, bool) -> Id =
            std::mem::transmute(objc_msgSend as *const ());
        let msg_trash: unsafe extern "C" fn(Id, Sel, Id, *mut Id, *mut Id) -> bool =
            std::mem::transmute(objc_msgSend as *const ());
        let msg_utf8: unsafe extern "C" fn(Id, Sel) -> *const c_char =
            std::mem::transmute(objc_msgSend as *const ());

        let pool_cls = objc_getClass(c"NSAutoreleasePool".as_ptr());
        let pool = if pool_cls.0.is_null() {
            Id(std::ptr::null_mut())
        } else {
            msg_cls_sel(pool_cls, sel_registerName(c"new".as_ptr()))
        };

        let res = (|| -> Result<(), String> {
            let ns_string_cls = objc_getClass(c"NSString".as_ptr());
            let ns_url_cls = objc_getClass(c"NSURL".as_ptr());
            let ns_fm_cls = objc_getClass(c"NSFileManager".as_ptr());
            if ns_string_cls.0.is_null() || ns_url_cls.0.is_null() || ns_fm_cls.0.is_null() {
                return Err("无法加载 Foundation 类".to_string());
            }

            let ns_path = msg_str_from_utf8(
                ns_string_cls,
                sel_registerName(c"stringWithUTF8String:".as_ptr()),
                c_path.as_ptr(),
            );
            if ns_path.0.is_null() {
                return Err("无法转换应用路径".to_string());
            }

            let url = msg_file_url(
                ns_url_cls,
                sel_registerName(c"fileURLWithPath:isDirectory:".as_ptr()),
                ns_path,
                true,
            );
            if url.0.is_null() {
                return Err("无法构造文件 URL".to_string());
            }

            let fm = msg_cls_sel(ns_fm_cls, sel_registerName(c"defaultManager".as_ptr()));
            let mut err = Id(std::ptr::null_mut());
            let ok = msg_trash(
                fm,
                sel_registerName(c"trashItemAtURL:resultingItemURL:error:".as_ptr()),
                url,
                std::ptr::null_mut(),
                &mut err,
            );
            if ok {
                Ok(())
            } else if !err.0.is_null() {
                let desc = msg_cls_sel(err, sel_registerName(c"localizedDescription".as_ptr()));
                let utf8 = if !desc.0.is_null() {
                    msg_utf8(desc, sel_registerName(c"UTF8String".as_ptr()))
                } else {
                    std::ptr::null()
                };
                if !utf8.is_null() {
                    Err(CStr::from_ptr(utf8).to_string_lossy().into_owned())
                } else {
                    Err("无法将应用移入废纸篓".to_string())
                }
            } else {
                Err("无法将应用移入废纸篓".to_string())
            }
        })();

        if !pool.0.is_null() {
            let msg_drain: unsafe extern "C" fn(Id, Sel) =
                std::mem::transmute(objc_msgSend as *const ());
            msg_drain(pool, sel_registerName(c"drain".as_ptr()));
        }
        res
    }
}

#[cfg(not(target_os = "macos"))]
fn trash_via_nsfilemanager(path: &Path) -> Result<(), String> {
    std::fs::remove_dir_all(path).map_err(|e| format!("删除失败: {e}"))
}

/// Every `.app` under the install dirs whose `CFBundleIdentifier` matches.
fn apps_with_identifier(identifier: &str, install_dir: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    if identifier.is_empty() {
        return found;
    }
    for dir in app_dirs(install_dir) {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("app") {
                continue;
            }
            let plist = path.join("Contents/Info.plist");
            if plist_string(&plist, "CFBundleIdentifier").as_deref() == Some(identifier) {
                found.push(path);
            }
        }
    }
    found
}

fn path_version_key(app: &Path) -> Option<crate::version::Version> {
    let plist = app.join("Contents/Info.plist");
    let ver = version_from_plist(&plist)?;
    crate::version::parse_version(&ver)
}

/// After a rename (`snow-shot.app` → `Snow Shot.app`), leftover copies that
/// share the same `CFBundleIdentifier` are moved to the Bin.
///
/// Keeps `prefer` when it is one of the copies; otherwise keeps the highest
/// version. Returns the paths that were trashed.
#[allow(dead_code)]
pub fn dedupe_same_identifier(install_dir: &str, prefer: Option<&Path>) -> Vec<PathBuf> {
    let mut by_id: std::collections::BTreeMap<String, Vec<PathBuf>> =
        std::collections::BTreeMap::new();
    for dir in app_dirs(install_dir) {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) != Some("app") {
                continue;
            }
            let plist = path.join("Contents/Info.plist");
            let Some(id) = plist_string(&plist, "CFBundleIdentifier") else {
                continue;
            };
            by_id.entry(id).or_default().push(path);
        }
    }

    let mut removed = Vec::new();
    for (_, paths) in by_id {
        if paths.len() < 2 {
            continue;
        }
        let keep = prefer
            .filter(|p| paths.iter().any(|c| c == *p))
            .map(|p| p.to_path_buf())
            .or_else(|| {
                paths
                    .iter()
                    .max_by(|a, b| match (path_version_key(a), path_version_key(b)) {
                        (Some(x), Some(y)) => x.cmp(&y),
                        (Some(_), None) => std::cmp::Ordering::Greater,
                        (None, Some(_)) => std::cmp::Ordering::Less,
                        (None, None) => a.cmp(b),
                    })
                    .cloned()
            });
        let Some(keep_path) = keep else {
            continue;
        };
        for old in &paths {
            if old == &keep_path {
                continue;
            }
            if trash_app_at(old).is_ok() {
                removed.push(old.clone());
            }
        }
    }
    removed
}

/// Remove other installs that share `keep`'s bundle identifier.
fn trash_other_copies(keep: &Path, install_dir: &str) {
    let plist = keep.join("Contents/Info.plist");
    let Some(ident) = plist_string(&plist, "CFBundleIdentifier") else {
        return;
    };
    for other in apps_with_identifier(&ident, install_dir) {
        if other != keep {
            let _ = trash_app_at(&other);
        }
    }
}

/// Directory for cached 256px PNG icons so startup doesn't re-run `sips`.
fn icon_cache_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join("Library/Caches/GitupLauncher/icons")
}

/// Strip any directory components and replace unsafe characters so an
/// untrusted filename (e.g. a GitHub release asset name) can never traverse
/// outside its intended parent directory.
pub fn sanitize_filename(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("file");
    let cleaned: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim_matches('.').to_string();
    if cleaned.is_empty() {
        "file".to_string()
    } else {
        cleaned
    }
}

/// Candidate `.icns` paths inside an app bundle, in preference order.
fn icon_candidates(app_dir: &Path) -> Vec<PathBuf> {
    let contents = app_dir.join("Contents");
    let plist = contents.join("Info.plist");
    let resources = contents.join("Resources");
    let mut out = Vec::new();
    let mut push = |p: PathBuf| {
        if p.exists() && !out.contains(&p) {
            out.push(p);
        }
    };
    for key in ["CFBundleIconFile", "CFBundleIconName"] {
        if let Some(name) = plist_string(&plist, key) {
            push(resources.join(&name));
            if !name.ends_with(".icns") {
                push(resources.join(format!("{name}.icns")));
            }
        }
    }
    for preferred in ["AppIcon.icns", "app.icns", "icon.icns", "Icon.icns"] {
        push(resources.join(preferred));
    }
    if let Ok(entries) = std::fs::read_dir(&resources) {
        let mut rest: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("icns"))
            .collect();
        rest.sort();
        for p in rest {
            push(p);
        }
    }
    out
}

/// The installed app's own icon, turned into PNG bytes by sips and cached on
/// disk keyed by bundle mtime so subsequent launches load instantly.
/// `slug` (`owner/repo`) helps find apps whose folder name no longer matches
/// the subscription (e.g. `Antigravity-Manager` → `Antigravity Tools.app`).
pub fn bundle_icon_png_for(
    bundle: &str,
    install_dir: &str,
    slug: Option<&str>,
) -> Option<Vec<u8>> {
    let app = resolve_app(bundle, install_dir, slug)?;
    let plist = app.path.join("Contents/Info.plist");
    let mtime = std::fs::metadata(&plist)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let cache_dir = icon_cache_dir();
    // Cache under the *resolved* stem so a rename still hits after discovery.
    let cached_png = cache_dir.join(format!("{}-{mtime}.png", sanitize_filename(&app.stem)));
    if let Ok(bytes) = std::fs::read(&cached_png) {
        if !bytes.is_empty() {
            return Some(bytes);
        }
    }
    if std::fs::create_dir_all(&cache_dir).is_err() {
        return None;
    }
    let seq = INSTALL_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp_png = cache_dir.join(format!(
        ".{}-{mtime}-{seq}.tmp.png",
        sanitize_filename(&app.stem)
    ));
    for icon in icon_candidates(&app.path) {
        let converted = run(
            Command::new("sips")
                .arg("-s")
                .arg("format")
                .arg("png")
                .arg("--resampleWidth")
                .arg("256")
                .arg(&icon)
                .arg("--out")
                .arg(&tmp_png),
        );
        if converted.is_ok() {
            if let Ok(bytes) = std::fs::read(&tmp_png) {
                if !bytes.is_empty() {
                    let _ = std::fs::rename(&tmp_png, &cached_png);
                    return Some(bytes);
                }
            }
        }
        let _ = std::fs::remove_file(&tmp_png);
    }
    None
}

/// The first `.app` bundle under `root`, preferring one whose name matches
/// the expected bundle. It never walks into a bundle it has already found.
fn find_app(root: &Path, bundle: &str) -> Option<PathBuf> {
    let mut fallback: Option<PathBuf> = None;
    let mut queue: Vec<(PathBuf, u32)> = vec![(root.to_path_buf(), 0)];
    while let Some((dir, depth)) = queue.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let Ok(kind) = entry.file_type() else { continue };
            if !kind.is_dir() {
                continue;
            }
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("app") {
                if path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.eq_ignore_ascii_case(bundle))
                {
                    return Some(path);
                }
                fallback.get_or_insert(path);
            } else if depth < 4 {
                queue.push((path, depth + 1));
            }
        }
    }
    fallback
}

/// Put the app inside a downloaded zip or dmg into the target folder,
/// replacing any existing copy safely with rollback on failure.
///
/// Each invocation uses its own isolated temp directory so concurrent
/// installations never interfere with one another. Returns the actual
/// installed bundle stem (without `.app`).
pub fn install_asset(
    file: &Path,
    kind: AssetKind,
    expected_bundle: &str,
    install_dir: &str,
    preserve_archive_name: bool,
) -> Result<String, String> {
    let seq = INSTALL_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = std::env::temp_dir()
        .join("gitup-launcher/install")
        .join(format!("{}-{seq}-{nanos}", sanitize_filename(expected_bundle)));
    std::fs::create_dir_all(&tmp).map_err(|e| format!("无法创建临时目录: {e}"))?;

    let mut mount: Option<PathBuf> = None;
    let result = (|| -> Result<String, String> {
        let src_app = match kind {
            AssetKind::Zip => {
                let out = tmp.join("unzipped");
                std::fs::create_dir_all(&out).map_err(|e| format!("{e}"))?;
                let unzip = run(Command::new("ditto").arg("-x").arg("-k").arg(file).arg(&out));
                if let Err(e) = unzip {
                    return Err(format!("解压失败: {e}"));
                }
                find_app(&out, expected_bundle)
                    .ok_or_else(|| "安装包里没有找到 .app".to_string())?
            }
            AssetKind::Dmg => {
                let mnt = tmp.join("mnt");
                std::fs::create_dir_all(&mnt).map_err(|e| format!("{e}"))?;
                let attach = run(
                    Command::new("hdiutil")
                        .arg("attach")
                        .arg("-nobrowse")
                        .arg("-readonly")
                        .arg("-mountpoint")
                        .arg(&mnt)
                        .arg(file),
                );
                if let Err(e) = attach {
                    return Err(format!("挂载安装包失败: {e}"));
                }
                mount = Some(mnt.clone());
                find_app(&mnt, expected_bundle)
                    .ok_or_else(|| "安装包里没有找到 .app".to_string())?
            }
        };

        let actual_bundle = if preserve_archive_name || expected_bundle.is_empty() {
            src_app
                .file_stem()
                .and_then(|s| s.to_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(expected_bundle)
                .to_string()
        } else {
            expected_bundle.to_string()
        };

        // Prefer the folder of an already-installed copy with the same
        // CFBundleIdentifier (even under a different `.app` name), so an
        // update does not land next to the old rename and leave two apps.
        let src_ident =
            plist_string(&src_app.join("Contents/Info.plist"), "CFBundleIdentifier");
        let existing = src_ident
            .as_deref()
            .map(|id| apps_with_identifier(id, install_dir))
            .unwrap_or_default();

        let target_dir = existing
            .iter()
            .find_map(|p| p.parent().map(|d| d.to_path_buf()))
            .or_else(|| {
                app_dirs(install_dir)
                    .into_iter()
                    .find(|d| d.join(format!("{actual_bundle}.app")).exists())
            })
            .unwrap_or_else(|| expand_install_dir(install_dir));
        if !target_dir.exists() {
            std::fs::create_dir_all(&target_dir)
                .map_err(|e| format!("无法创建安装目录 {}: {e}", target_dir.display()))?;
        }

        let dst = target_dir.join(format!("{actual_bundle}.app"));
        // Place the backup in the same directory/volume as `dst` so `rename`
        // stays atomic even when `install_dir` is on an external disk.
        let backup = target_dir.join(format!(
            ".{}.bak.{seq}-{nanos}.app",
            sanitize_filename(&actual_bundle)
        ));
        let had_old = dst.exists();
        if had_old {
            quit_running_app(&actual_bundle);
            std::fs::rename(&dst, &backup).map_err(|e| format!("无法移开旧版本: {e}"))?;
        }
        // Quit any differently named copy we are about to replace, so the
        // new bundle is not blocked by a still-running old process.
        for old in &existing {
            if old != &dst {
                if let Some(stem) = old.file_stem().and_then(|s| s.to_str()) {
                    quit_running_app(stem);
                }
            }
        }
        let copied = run(Command::new("ditto").arg(&src_app).arg(&dst));
        match copied {
            Ok(_) => {
                if had_old {
                    let _ = std::fs::remove_dir_all(&backup);
                }
                // Only strip quarantine for curated built-in apps; custom
                // third-party repos keep macOS Gatekeeper protection intact.
                if !preserve_archive_name {
                    let _ = run(Command::new("xattr").args(["-cr"]).arg(&dst));
                }
                // Drop leftover copies that share this identifier
                // (`snow-shot.app` after installing `Snow Shot.app`).
                trash_other_copies(&dst, install_dir);
                Ok(actual_bundle)
            }
            Err(e) => {
                let _ = std::fs::remove_dir_all(&dst);
                if had_old {
                    let _ = std::fs::rename(&backup, &dst);
                }
                Err(format!("拷贝到 {} 失败: {e}", target_dir.display()))
            }
        }
    })();

    if let Some(m) = &mount {
        if run(Command::new("hdiutil").arg("detach").arg(m)).is_err() {
            let _ = run(Command::new("hdiutil").args(["detach", "-force"]).arg(m));
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_strips_punctuation() {
        assert_eq!(normalize_bundle_key("Snow Shot"), "snowshot");
        assert_eq!(normalize_bundle_key("snow-shot"), "snowshot");
        assert_eq!(normalize_bundle_key("A7C2Tools"), normalize_bundle_key("a7c2-tools"));
    }

    #[test]
    fn resolves_renamed_antigravity_tools() {
        if !PathBuf::from("/Applications/Antigravity Tools.app").exists() {
            return;
        }
        let app = resolve_app(
            "Antigravity-Manager",
            "/Applications",
            Some("lbjlaq/Antigravity-Manager"),
        )
        .expect("should find Antigravity Tools via slug");
        assert_eq!(app.stem, "Antigravity Tools");
        assert!(bundle_icon_png_for(
            "Antigravity-Manager",
            "/Applications",
            Some("lbjlaq/Antigravity-Manager"),
        )
        .is_some());
    }

    #[test]
    fn does_not_pick_google_antigravity() {
        if !PathBuf::from("/Applications/Antigravity.app").exists() {
            return;
        }
        let app = resolve_app(
            "Antigravity-Manager",
            "/Applications",
            Some("lbjlaq/Antigravity-Manager"),
        );
        if let Some(app) = app {
            assert_ne!(app.stem, "Antigravity");
        }
    }

    #[test]
    fn trash_via_nsfilemanager_moves_dummy_bundle_to_trash() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("gitup-trash-test-{stamp}"));
        let dummy = dir.join("DummyTestApp.app");
        std::fs::create_dir_all(dummy.join("Contents")).unwrap();
        std::fs::write(dummy.join("Contents/Info.plist"), b"test").unwrap();

        trash_via_nsfilemanager(&dummy).expect("NSFileManager trash should succeed");
        assert!(!dummy.exists(), "source bundle should be moved to Trash");

        if let Ok(home) = std::env::var("HOME") {
            let trashed = PathBuf::from(home).join(".Trash/DummyTestApp.app");
            if trashed.exists() {
                let _ = std::fs::remove_dir_all(&trashed);
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_with_timeout_kills_slow_process() {
        let err = run_with_timeout(
            Command::new("/bin/sleep").arg("5"),
            std::time::Duration::from_millis(100),
        )
        .expect_err("sleep should time out");
        assert!(err.contains("超时"));
    }
}
