//! Local macOS bundle management: discovery, installation, launching,
//! native NSFileManager trash-based uninstall, and icon decoding.

use crate::github::AssetKind;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

static INSTALL_SEQ: AtomicU64 = AtomicU64::new(1);

pub fn run(cmd: &mut Command) -> Result<String, String> {
    let prog = cmd.get_program().to_string_lossy().to_string();
    let out = cmd.output().map_err(|e| format!("无法运行 {prog}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn run_with_timeout(cmd: &mut Command, timeout: std::time::Duration) -> Result<String, String> {
    use std::process::Stdio;
    let prog = cmd.get_program().to_string_lossy().to_string();
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("无法运行 {prog}: {e}"))?;
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let out = child.wait_with_output().map_err(|e| format!("等待 {prog} 失败: {e}"))?;
                return if out.status.success() {
                    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
                } else {
                    Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
                };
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

pub fn expand_install_dir(install_dir: &str) -> PathBuf {
    let t = install_dir.trim();
    if t.is_empty() {
        return PathBuf::from("/Applications");
    }
    if let Ok(home) = std::env::var("HOME") {
        if t == "~" {
            return PathBuf::from(home);
        }
        if let Some(rest) = t.strip_prefix("~/") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(t)
}

fn app_dirs(install_dir: &str) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let mut push = |p: PathBuf| if !dirs.contains(&p) { dirs.push(p); };
    push(expand_install_dir(install_dir));
    push(PathBuf::from("/Applications"));
    if let Ok(home) = std::env::var("HOME") {
        let d = PathBuf::from(home).join("Applications");
        if d.is_dir() {
            push(d);
        }
    }
    dirs
}

fn quit_running_app(bundle: &str) {
    if bundle.is_empty() {
        return;
    }
    let ok = run_with_timeout(
        Command::new("osascript").args([
            "-e", "on run argv",
            "-e", "set appName to item 1 of argv",
            "-e", "if application appName is running then tell application appName to quit",
            "-e", "end run", "--", bundle,
        ]),
        std::time::Duration::from_secs(3),
    )
    .is_ok();
    if ok {
        std::thread::sleep(std::time::Duration::from_millis(350));
    }
}

pub fn cleanup_stale_temp() {
    let root = std::env::temp_dir().join("gitup-launcher");
    let cutoff = std::time::Duration::from_secs(24 * 3600);
    for sub in ["download", "install", "self-update"] {
        let Ok(entries) = std::fs::read_dir(root.join(sub)) else { continue };
        for entry in entries.flatten() {
            let Ok(meta) = entry.metadata() else { continue };
            let stale = meta.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e > cutoff);
            if stale {
                let p = entry.path();
                if meta.is_dir() { let _ = std::fs::remove_dir_all(p); } else { let _ = std::fs::remove_file(p); }
            }
        }
    }
}

fn normalize_key(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect()
}

fn read_plist(plist: &Path) -> Option<Value> {
    let json = run(Command::new("/usr/bin/plutil").args(["-convert", "json", "-o", "-"]).arg(plist)).ok()?;
    serde_json::from_str(&json).ok()
}

fn plist_str(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

#[derive(Clone, Debug)]
pub struct ResolvedApp {
    pub path: PathBuf,
    pub stem: String,
}

pub fn resolve_app(bundle: &str, install_dir: &str, slug: Option<&str>) -> Option<ResolvedApp> {
    if bundle.is_empty() {
        return None;
    }
    for dir in app_dirs(install_dir) {
        let exact = dir.join(format!("{bundle}.app"));
        if exact.join("Contents/Info.plist").exists() {
            return Some(ResolvedApp { path: exact, stem: bundle.to_string() });
        }
    }
    let want = normalize_key(bundle);
    if want.is_empty() {
        return None;
    }
    let owner_key = slug.and_then(|s| s.split_once('/')).map(|(o, _)| normalize_key(o)).filter(|s| !s.is_empty());
    let repo_key = slug.and_then(|s| s.split_once('/')).map(|(_, r)| {
        normalize_key(r.trim_end_matches("-macOS").trim_end_matches("-macos").trim_end_matches("-MacOS"))
    }).filter(|s| !s.is_empty());

    let mut best: Option<(i32, ResolvedApp)> = None;
    for dir in app_dirs(install_dir) {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for path in entries.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|s| s.to_str()) == Some("app")) {
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else { continue };
            let Some(plist) = read_plist(&path.join("Contents/Info.plist")) else { continue };
            let stem_k = normalize_key(stem);
            let name_k = normalize_key(&plist_str(&plist, "CFBundleName").unwrap_or_default());
            let disp_k = normalize_key(&plist_str(&plist, "CFBundleDisplayName").unwrap_or_default());
            let ident = plist_str(&plist, "CFBundleIdentifier").unwrap_or_default().to_ascii_lowercase();

            let mut score = if stem_k == want || name_k == want || disp_k == want {
                100
            } else {
                let overlap = [stem_k.as_str(), name_k.as_str(), disp_k.as_str()]
                    .into_iter()
                    .map(|k| k.chars().zip(want.chars()).take_while(|(a, b)| a == b).count())
                    .max()
                    .unwrap_or(0);
                if overlap >= 8 { 40 + overlap as i32 } else { 0 }
            };
            if let Some(repo) = &repo_key {
                if stem_k.contains(repo) || name_k.contains(repo) || disp_k.contains(repo) {
                    score = score.max(80);
                }
            }
            if let Some(owner) = &owner_key {
                if ident.contains(owner) {
                    score += 50;
                } else if score < 100 {
                    score -= 60;
                }
            }
            if score >= 55 && best.as_ref().is_none_or(|(s, _)| score > *s) {
                best = Some((score, ResolvedApp { path: path.clone(), stem: stem.to_string() }));
            }
        }
    }
    best.map(|(_, app)| app)
}

pub fn installed_version(bundle: &str, install_dir: &str) -> Option<String> {
    installed_version_for(bundle, install_dir, None)
}

pub fn installed_version_for(bundle: &str, install_dir: &str, slug: Option<&str>) -> Option<String> {
    let app = resolve_app(bundle, install_dir, slug)?;
    let plist = read_plist(&app.path.join("Contents/Info.plist"))?;
    plist_str(&plist, "CFBundleShortVersionString").or_else(|| plist_str(&plist, "CFBundleVersion"))
}

pub fn discover_bundle_stem(bundle: &str, install_dir: &str, slug: &str) -> Option<String> {
    let app = resolve_app(bundle, install_dir, Some(slug))?;
    (app.stem != bundle).then_some(app.stem)
}

pub fn open_app_for(bundle: &str, install_dir: &str, slug: Option<&str>) -> Result<(), String> {
    let timeout = std::time::Duration::from_secs(3);
    if let Some(app) = resolve_app(bundle, install_dir, slug) {
        return run_with_timeout(Command::new("open").arg(&app.path), timeout).map(|_| ());
    }
    run_with_timeout(Command::new("open").args(["-a", bundle]), timeout).map(|_| ())
}

pub fn reveal_in_finder_for(bundle: &str, install_dir: &str, slug: Option<&str>) -> Result<(), String> {
    let app = resolve_app(bundle, install_dir, slug).ok_or_else(|| "没有在本机找到该应用".to_string())?;
    run_with_timeout(Command::new("open").arg("-R").arg(&app.path), std::time::Duration::from_secs(3)).map(|_| ())
}

pub fn uninstall_app_for(bundle: &str, install_dir: &str, slug: Option<&str>) -> Result<(), String> {
    let app = resolve_app(bundle, install_dir, slug).ok_or_else(|| "没有在本机找到该应用".to_string())?;
    trash_app_at(&app.path)
}

fn trash_app_at(app: &Path) -> Result<(), String> {
    let stem = app.file_stem().and_then(|s| s.to_str()).unwrap_or("app");
    quit_running_app(stem);
    if let Some(exec) = read_plist(&app.join("Contents/Info.plist")).and_then(|v| plist_str(&v, "CFBundleExecutable")) {
        let _ = Command::new("/usr/bin/pkill").args(["-x", &exec]).status();
    }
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
    let c_path = CString::new(path.as_os_str().as_bytes()).map_err(|_| "应用路径包含无效字符".to_string())?;
    unsafe {
        let msg0: unsafe extern "C" fn(Id, Sel) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let msg_s: unsafe extern "C" fn(Id, Sel, *const c_char) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let msg_u: unsafe extern "C" fn(Id, Sel, Id, bool) -> Id = std::mem::transmute(objc_msgSend as *const ());
        let msg_t: unsafe extern "C" fn(Id, Sel, Id, *mut Id, *mut Id) -> bool = std::mem::transmute(objc_msgSend as *const ());
        let msg_c: unsafe extern "C" fn(Id, Sel) -> *const c_char = std::mem::transmute(objc_msgSend as *const ());

        let pool_cls = objc_getClass(c"NSAutoreleasePool".as_ptr());
        let pool = if pool_cls.0.is_null() { Id(std::ptr::null_mut()) } else { msg0(pool_cls, sel_registerName(c"new".as_ptr())) };
        let res = (|| -> Result<(), String> {
            let ns_path = msg_s(objc_getClass(c"NSString".as_ptr()), sel_registerName(c"stringWithUTF8String:".as_ptr()), c_path.as_ptr());
            let url = msg_u(objc_getClass(c"NSURL".as_ptr()), sel_registerName(c"fileURLWithPath:isDirectory:".as_ptr()), ns_path, true);
            if ns_path.0.is_null() || url.0.is_null() {
                return Err("无法构造文件 URL".to_string());
            }
            let fm = msg0(objc_getClass(c"NSFileManager".as_ptr()), sel_registerName(c"defaultManager".as_ptr()));
            let mut err = Id(std::ptr::null_mut());
            if msg_t(fm, sel_registerName(c"trashItemAtURL:resultingItemURL:error:".as_ptr()), url, std::ptr::null_mut(), &mut err) {
                return Ok(());
            }
            if !err.0.is_null() {
                let desc = msg0(err, sel_registerName(c"localizedDescription".as_ptr()));
                let utf8 = if !desc.0.is_null() { msg_c(desc, sel_registerName(c"UTF8String".as_ptr())) } else { std::ptr::null() };
                if !utf8.is_null() {
                    return Err(CStr::from_ptr(utf8).to_string_lossy().into_owned());
                }
            }
            Err("无法将应用移入废纸篓".to_string())
        })();
        if !pool.0.is_null() {
            let drain: unsafe extern "C" fn(Id, Sel) = std::mem::transmute(objc_msgSend as *const ());
            drain(pool, sel_registerName(c"drain".as_ptr()));
        }
        res
    }
}

#[cfg(not(target_os = "macos"))]
fn trash_via_nsfilemanager(path: &Path) -> Result<(), String> {
    std::fs::remove_dir_all(path).map_err(|e| format!("删除失败: {e}"))
}

fn apps_with_identifier(identifier: &str, install_dir: &str) -> Vec<PathBuf> {
    if identifier.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for dir in app_dirs(install_dir) {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for path in entries.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|s| s.to_str()) == Some("app")) {
            if read_plist(&path.join("Contents/Info.plist"))
                .and_then(|v| plist_str(&v, "CFBundleIdentifier"))
                .as_deref()
                == Some(identifier)
            {
                found.push(path);
            }
        }
    }
    found
}

pub fn sanitize_filename(name: &str) -> String {
    let base = Path::new(name).file_name().and_then(|s| s.to_str()).unwrap_or("file");
    let cleaned: String = base
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '_' })
        .collect::<String>()
        .trim_matches('.')
        .to_string();
    if cleaned.is_empty() { "file".to_string() } else { cleaned }
}

pub fn bundle_icon_png_for(bundle: &str, install_dir: &str, slug: Option<&str>) -> Option<Vec<u8>> {
    let app = resolve_app(bundle, install_dir, slug)?;
    let plist_path = app.path.join("Contents/Info.plist");
    let mtime = std::fs::metadata(&plist_path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let cache_dir = PathBuf::from(home).join("Library/Caches/GitupLauncher/icons");
    let cached = cache_dir.join(format!("{}-{mtime}.png", sanitize_filename(&app.stem)));
    if let Ok(bytes) = std::fs::read(&cached) {
        if !bytes.is_empty() {
            return Some(bytes);
        }
    }
    std::fs::create_dir_all(&cache_dir).ok()?;

    let resources = app.path.join("Contents/Resources");
    let mut icons = Vec::new();
    if let Some(plist) = read_plist(&plist_path) {
        for key in ["CFBundleIconFile", "CFBundleIconName"] {
            if let Some(n) = plist_str(&plist, key) {
                icons.push(resources.join(&n));
                if !n.ends_with(".icns") {
                    icons.push(resources.join(format!("{n}.icns")));
                }
            }
        }
    }
    for name in ["AppIcon.icns", "app.icns", "icon.icns", "Icon.icns"] {
        icons.push(resources.join(name));
    }
    if let Ok(entries) = std::fs::read_dir(&resources) {
        let mut extra: Vec<PathBuf> = entries.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|s| s.to_str()) == Some("icns")).collect();
        extra.sort();
        icons.extend(extra);
    }

    let seq = INSTALL_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = cache_dir.join(format!(".{}-{mtime}-{seq}.tmp.png", sanitize_filename(&app.stem)));
    for icon in icons.into_iter().filter(|p| p.exists()) {
        if run(Command::new("sips").args(["-s", "format", "png", "--resampleWidth", "256"]).arg(&icon).arg("--out").arg(&tmp)).is_ok() {
            if let Ok(bytes) = std::fs::read(&tmp) {
                if !bytes.is_empty() {
                    let _ = std::fs::rename(&tmp, &cached);
                    return Some(bytes);
                }
            }
        }
        let _ = std::fs::remove_file(&tmp);
    }
    None
}

pub fn find_app(root: &Path, preferred: &str) -> Option<PathBuf> {
    let mut fallback = None;
    let mut queue = vec![(root.to_path_buf(), 0u32)];
    while let Some((dir, depth)) = queue.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|k| k.is_dir()) {
                continue;
            }
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("app") {
                if !preferred.is_empty()
                    && path.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case(preferred))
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

/// Shared archive extractor (`zip` via `ditto`, `dmg` via `hdiutil`) used by both
/// app installs and self-updates. Calls `on_app` while any DMG remains mounted.
pub fn with_extracted_app<T>(
    file: &Path,
    kind: AssetKind,
    tmp: &Path,
    preferred: &str,
    on_app: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    let mut mount: Option<PathBuf> = None;
    let res = (|| {
        let src_app = match kind {
            AssetKind::Zip => {
                let out = tmp.join("unzipped");
                std::fs::create_dir_all(&out).map_err(|e| format!("{e}"))?;
                run(Command::new("ditto").arg("-x").arg("-k").arg(file).arg(&out)).map_err(|e| format!("解压失败: {e}"))?;
                find_app(&out, preferred).ok_or_else(|| "安装包里没有找到 .app".to_string())?
            }
            AssetKind::Dmg => {
                let mnt = tmp.join("mnt");
                std::fs::create_dir_all(&mnt).map_err(|e| format!("{e}"))?;
                run(Command::new("hdiutil").args(["attach", "-nobrowse", "-readonly", "-mountpoint"]).arg(&mnt).arg(file))
                    .map_err(|e| format!("挂载安装包失败: {e}"))?;
                mount = Some(mnt.clone());
                find_app(&mnt, preferred).ok_or_else(|| "安装包里没有找到 .app".to_string())?
            }
        };
        on_app(&src_app)
    })();
    if let Some(m) = &mount {
        if run(Command::new("hdiutil").arg("detach").arg(m)).is_err() {
            let _ = run(Command::new("hdiutil").args(["detach", "-force"]).arg(m));
        }
    }
    res
}

pub fn install_asset(
    file: &Path,
    kind: AssetKind,
    expected_bundle: &str,
    install_dir: &str,
    preserve_archive_name: bool,
) -> Result<String, String> {
    let seq = INSTALL_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let tmp = std::env::temp_dir().join("gitup-launcher/install").join(format!("{}-{seq}-{nanos}", sanitize_filename(expected_bundle)));
    std::fs::create_dir_all(&tmp).map_err(|e| format!("无法创建临时目录: {e}"))?;

    let result = with_extracted_app(file, kind, &tmp, expected_bundle, |src_app| {
        let actual_bundle = if preserve_archive_name || expected_bundle.is_empty() {
            src_app.file_stem().and_then(|s| s.to_str()).filter(|s| !s.is_empty()).unwrap_or(expected_bundle).to_string()
        } else {
            expected_bundle.to_string()
        };
        let src_ident = read_plist(&src_app.join("Contents/Info.plist")).and_then(|v| plist_str(&v, "CFBundleIdentifier"));
        let existing = src_ident.as_deref().map(|id| apps_with_identifier(id, install_dir)).unwrap_or_default();
        let target_dir = existing
            .iter()
            .find_map(|p| p.parent().map(Path::to_path_buf))
            .or_else(|| app_dirs(install_dir).into_iter().find(|d| d.join(format!("{actual_bundle}.app")).exists()))
            .unwrap_or_else(|| expand_install_dir(install_dir));
        if !target_dir.exists() {
            std::fs::create_dir_all(&target_dir).map_err(|e| format!("无法创建安装目录 {}: {e}", target_dir.display()))?;
        }
        let dst = target_dir.join(format!("{actual_bundle}.app"));
        let backup = target_dir.join(format!(".{}.bak.{seq}-{nanos}.app", sanitize_filename(&actual_bundle)));
        let had_old = dst.exists();
        if had_old {
            quit_running_app(&actual_bundle);
            std::fs::rename(&dst, &backup).map_err(|e| format!("无法移开旧版本: {e}"))?;
        }
        for old in existing.iter().filter(|p| *p != &dst) {
            if let Some(stem) = old.file_stem().and_then(|s| s.to_str()) {
                quit_running_app(stem);
            }
        }
        match run(Command::new("ditto").arg(src_app).arg(&dst)) {
            Ok(_) => {
                if had_old {
                    let _ = std::fs::remove_dir_all(&backup);
                }
                if !preserve_archive_name {
                    let _ = run(Command::new("xattr").args(["-cr"]).arg(&dst));
                }
                if let Some(id) = src_ident.as_deref() {
                    for other in apps_with_identifier(id, install_dir).into_iter().filter(|p| p != &dst) {
                        let _ = trash_app_at(&other);
                    }
                }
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
    });
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

// ------------------------------------------------------------ icon decoding

pub fn decode_png_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(bytes);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("图标无法解码: {e}"))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| format!("{e}"))?;
    let raw = &buf[..info.buffer_size()];
    let (w, h) = (info.width, info.height);
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => raw.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::Grayscale => raw.iter().copied().flat_map(|g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => raw.chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        other => return Err(format!("不支持的图标颜色布局: {other:?}")),
    };
    Ok((w, h, rgba))
}

pub fn clear_white_plate(width: u32, height: u32, rgba: &mut [u8]) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return;
    }
    let white = |buf: &[u8], i: usize| {
        let p = &buf[i * 4..i * 4 + 4];
        p[3] > 200 && p[0] > 232 && p[1] > 232 && p[2] > 232
    };
    let mut stack = Vec::new();
    for x in 0..w {
        for y in [0, h - 1] {
            if white(rgba, y * w + x) { stack.push((x, y)); }
        }
    }
    for y in 0..h {
        for x in [0, w - 1] {
            if white(rgba, y * w + x) { stack.push((x, y)); }
        }
    }
    while let Some((x, y)) = stack.pop() {
        let i = y * w + x;
        if !white(rgba, i) { continue; }
        rgba[i * 4 + 3] = 0;
        if x > 0 { stack.push((x - 1, y)); }
        if x + 1 < w { stack.push((x + 1, y)); }
        if y > 0 { stack.push((x, y - 1)); }
        if y + 1 < h { stack.push((x, y + 1)); }
    }
}

pub fn artwork_uv(width: u32, height: u32, rgba: &[u8]) -> (f32, f32, f32, f32) {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return (0.0, 0.0, 1.0, 1.0);
    }
    let (mut x0, mut y0, mut x1, mut y1, mut seen) = (width, height, 0u32, 0u32, false);
    for y in 0..height {
        for x in 0..width {
            if rgba[(y as usize * w + x as usize) * 4 + 3] > 16 {
                seen = true;
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    if !seen {
        (0.0, 0.0, 1.0, 1.0)
    } else {
        (x0 as f32 / width as f32, y0 as f32 / height as f32, x1 as f32 / width as f32, y1 as f32 / height as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_strips_punctuation() {
        assert_eq!(normalize_key("Snow Shot"), "snowshot");
        assert_eq!(normalize_key("snow-shot"), "snowshot");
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
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("gitup-trash-test-{stamp}"));
        let dummy = dir.join("DummyTestApp.app");
        std::fs::create_dir_all(dummy.join("Contents")).unwrap();
        std::fs::write(dummy.join("Contents/Info.plist"), b"test").unwrap();
        trash_via_nsfilemanager(&dummy).expect("NSFileManager trash should succeed");
        assert!(!dummy.exists());
        if let Ok(home) = std::env::var("HOME") {
            let _ = std::fs::remove_dir_all(PathBuf::from(home).join(".Trash/DummyTestApp.app"));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_with_timeout_kills_slow_process() {
        let err = run_with_timeout(Command::new("/bin/sleep").arg("5"), std::time::Duration::from_millis(100)).unwrap_err();
        assert!(err.contains("超时"));
    }
}
