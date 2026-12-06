//! Self-update engine for Gitup Launcher itself.

use crate::github::{AssetKind, ReleaseInfo};
use crate::install::{expand_install_dir, run, with_extracted_app};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

const DEFAULT_SELF_REPO: &str = "zdx8/GitupLauncher";
const SELF_BUNDLE_NAME: &str = "Gitup Launcher";

pub fn self_repo_slug() -> String {
    std::env::var("GITUP_SELF_REPO")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| s.contains('/'))
        .unwrap_or_else(|| DEFAULT_SELF_REPO.to_string())
}

pub fn current_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn current_app_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let macos = exe.parent().filter(|p| p.file_name().and_then(|s| s.to_str()) == Some("MacOS"))?;
    let contents = macos.parent().filter(|p| p.file_name().and_then(|s| s.to_str()) == Some("Contents"))?;
    let bundle = contents.parent().filter(|p| p.extension().and_then(|s| s.to_str()) == Some("app"))?;
    Some(bundle.to_path_buf())
}

pub enum SelfUpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(ReleaseInfo),
    Downloading { done: u64, total: u64, cancel: Arc<AtomicBool> },
    Staging,
    Ready { version: String, staged_app: PathBuf, staging_dir: PathBuf },
    Error(String),
}

impl SelfUpdateState {
    pub fn is_busy(&self) -> bool {
        matches!(self, Self::Checking | Self::Downloading { .. } | Self::Staging)
    }

    pub fn progress_pct(&self) -> Option<u8> {
        if let Self::Downloading { done, total, .. } = self {
            if *total > 0 {
                return Some(((*done as f32 / *total as f32) * 100.0).round().clamp(0.0, 100.0) as u8);
            }
        }
        None
    }
}

pub fn stage_update(file: &Path, kind: AssetKind) -> Result<(PathBuf, PathBuf), String> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let staging_dir = std::env::temp_dir().join("gitup-launcher/self-update").join(format!("stage-{nanos}"));
    std::fs::create_dir_all(&staging_dir).map_err(|e| format!("无法创建更新暂存目录: {e}"))?;
    let staged_app = staging_dir.join(format!("{SELF_BUNDLE_NAME}.app"));

    let outcome = with_extracted_app(file, kind, &staging_dir, "gitup", |src_app| {
        run(Command::new("ditto").arg(src_app).arg(&staged_app)).map_err(|e| format!("暂存新版本失败: {e}"))?;
        if !staged_app.join("Contents/Info.plist").exists() || !staged_app.join("Contents/MacOS/gitup-launcher").exists() {
            return Err("暂存的应用包不完整（缺少 Info.plist 或主程序）".to_string());
        }
        run(Command::new("codesign").args(["--verify", "--deep", "--strict"]).arg(&staged_app))
            .map_err(|e| format!("新版本代码签名校验失败，已中止更新: {e}"))?;
        let _ = run(Command::new("xattr").args(["-cr"]).arg(&staged_app));
        Ok(staged_app.clone())
    });

    let _ = std::fs::remove_dir_all(staging_dir.join("unzipped"));
    let _ = std::fs::remove_dir_all(staging_dir.join("mnt"));
    match outcome {
        Ok(app) => Ok((app, staging_dir)),
        Err(e) => {
            let _ = std::fs::remove_dir_all(&staging_dir);
            Err(e)
        }
    }
}

pub fn apply_and_relaunch(staged_app: &Path, staging_dir: &Path, install_dir: &str) -> Result<(), String> {
    if !staged_app.exists() {
        return Err("暂存的新版本已失效，请重新检查更新".to_string());
    }
    let target_app = current_app_bundle()
        .unwrap_or_else(|| expand_install_dir(install_dir).join(format!("{SELF_BUNDLE_NAME}.app")));
    if let Some(parent) = target_app.parent().filter(|p| !p.exists()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("无法创建目标目录 {}: {e}", parent.display()))?;
    }
    if let Some(parent) = target_app.parent() {
        let probe = parent.join(format!(".gitup-write-test.{}", std::process::id()));
        if std::fs::File::create(&probe).is_err() {
            return Err("没有权限写入目标目录，请先移至 ~/Applications 或手动替换".to_string());
        }
        let _ = std::fs::remove_file(&probe);
    }
    let pid = std::process::id().to_string();
    let script = r#"
pid="$1"; src="$2"; dst="$3"; tmp="$4"; i=0
while kill -0 "$pid" 2>/dev/null && [ "$i" -lt 100 ]; do sleep 0.1; i=$((i + 1)); done
kill -0 "$pid" 2>/dev/null && exit 1
backup="${dst}.old.$$"; rm -rf "$backup"
[ -e "$dst" ] && { mv "$dst" "$backup" || exit 1; }
if ditto "$src" "$dst"; then
  rm -rf "$backup" "$tmp"; xattr -cr "$dst" 2>/dev/null || true; open "$dst"
else
  [ -e "$backup" ] && { rm -rf "$dst"; mv "$backup" "$dst"; }
  rm -rf "$tmp"
fi
"#;
    Command::new("/bin/sh")
        .args(["-c", script, "gitup-self-updater", &pid])
        .arg(staged_app)
        .arg(&target_app)
        .arg(staging_dir)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("无法启动更新替换脚本: {e}"))?;
    Ok(())
}
