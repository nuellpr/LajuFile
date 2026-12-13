//! GitHub Releases update checker and verified self-updater.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::Deserialize;
use url::Url;

#[cfg(not(target_os = "macos"))]
use crate::installer::APP_BIN;

pub const GITHUB_LATEST_API: &str = "https://api.github.com/repos/nuellpr/LajuFile/releases/latest";
pub const GITHUB_RELEASES_PAGE: &str = "https://github.com/nuellpr/LajuFile/releases";
pub const MICROSOFT_STORE_URL: &str = "ms-windows-store://pdp/?ProductId=9PNDLFXC28QP";

/// Optional compile-time Ed25519 release signing public key (64 hex chars = 32 bytes).
/// When embedded by release CI (`LAJUFILE_UPDATE_PUBKEY_HEX`), `SHA256SUMS.txt.sig`
/// verification is mandatory and fail-closed on every platform.
const PINNED_UPDATE_PUBKEY_HEX: Option<&str> = option_env!("LAJUFILE_UPDATE_PUBKEY_HEX");

async fn read_bounded_bytes(
    resp: &mut reqwest::Response,
    max_bytes: usize,
    label: &str,
) -> Result<Vec<u8>, String> {
    if resp
        .content_length()
        .is_some_and(|len| len > max_bytes as u64)
    {
        return Err(format!("{label} is unexpectedly large"));
    }
    let mut buf = Vec::new();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("{label} read failed: {e}"))?
    {
        if buf.len().saturating_add(chunk.len()) > max_bytes {
            return Err(format!("{label} is unexpectedly large"));
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(buf)
}

/// Verifies a detached Ed25519 signature (raw 64 bytes or hex-encoded) over `manifest_bytes`.
pub fn verify_manifest_ed25519(
    manifest_bytes: &[u8],
    sig_bytes: &[u8],
    pubkey_hex: &str,
) -> Result<(), String> {
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};

    let key_raw = hex::decode(pubkey_hex.trim())
        .map_err(|_| "Invalid embedded Ed25519 public key hex".to_string())?;
    let key_arr: [u8; 32] = key_raw
        .try_into()
        .map_err(|_| "Embedded Ed25519 public key must be 32 bytes".to_string())?;
    let verifying_key = VerifyingKey::from_bytes(&key_arr)
        .map_err(|e| format!("Invalid Ed25519 public key: {e}"))?;

    let sig_raw: Vec<u8> = if sig_bytes.len() == 64 {
        sig_bytes.to_vec()
    } else if let Ok(text) = std::str::from_utf8(sig_bytes) {
        hex::decode(text.trim()).map_err(|_| "Invalid Ed25519 signature format".to_string())?
    } else {
        return Err("Invalid Ed25519 signature length".to_string());
    };
    let sig_arr: [u8; 64] = sig_raw
        .try_into()
        .map_err(|_| "Ed25519 signature must be 64 bytes".to_string())?;
    let signature = Signature::from_bytes(&sig_arr);
    verifying_key
        .verify(manifest_bytes, &signature)
        .map_err(|_| {
            "SHA256SUMS.txt failed Ed25519 cryptographic signature verification".to_string()
        })
}

fn is_msix_exe_path(exe_path: &Path) -> bool {
    let has_manifest = exe_path
        .parent()
        .is_some_and(|dir| dir.join("AppxManifest.xml").is_file());
    let in_windows_apps = exe_path
        .to_string_lossy()
        .to_ascii_lowercase()
        .contains("\\windowsapps\\");
    has_manifest || in_windows_apps
}

/// Returns `true` when running from a Windows MSIX / Microsoft Store package.
pub fn is_msix_packaged() -> bool {
    if !cfg!(windows) {
        return false;
    }
    std::env::current_exe()
        .ok()
        .is_some_and(|p| is_msix_exe_path(&p))
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub tag: String,
    pub version: String,
    pub notes: String,
    pub release_url: String,
    pub asset_name: Option<String>,
    pub asset_url: Option<String>,
    pub asset_size: Option<u64>,
    pub checksums_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct UpdateCheck {
    pub current: String,
    pub latest: UpdateInfo,
    pub has_update: bool,
}

#[derive(Debug, Clone)]
pub enum UpdateEvent {
    Checked(Result<UpdateCheck, String>),
    DownloadProgress { downloaded: u64, total: Option<u64> },
    ReadyToApply(Result<PathBuf, String>),
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let clean = raw.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next()?.trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

pub fn validate_update_download_url(raw: &str) -> Result<Url, String> {
    let url = Url::parse(raw.trim()).map_err(|e| format!("Invalid update URL: {e}"))?;
    if url.scheme() != "https" {
        return Err("Update URL must use HTTPS".to_string());
    }
    let host = url
        .host_str()
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| "Update URL missing host".to_string())?;
    let allowed = matches!(
        host.as_str(),
        "github.com"
            | "api.github.com"
            | "objects.githubusercontent.com"
            | "release-assets.githubusercontent.com"
            | "codeload.github.com"
    );
    if !allowed {
        return Err(format!("Untrusted update host: {host}"));
    }
    Ok(url)
}

pub fn select_asset_for_platform(assets: &[ReleaseAsset]) -> Option<&ReleaseAsset> {
    select_asset_for_target(assets, std::env::consts::OS, std::env::consts::ARCH)
}

pub fn select_asset_for_target<'a>(
    assets: &'a [ReleaseAsset],
    os: &str,
    arch: &str,
) -> Option<&'a ReleaseAsset> {
    let arch_tokens: &[&str] = match arch {
        "x86_64" => &["-x64-", "x86_64", "amd64"],
        "aarch64" => &["-arm64-", "aarch64", "arm64"],
        "x86" => &["-x86-", "i686"],
        other => {
            return assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().contains(other));
        }
    };
    let os_matches = |asset: &ReleaseAsset| -> bool {
        let lower = asset.name.to_ascii_lowercase();
        match os {
            "windows" => lower.contains("windows") && lower.ends_with(".exe"),
            "macos" => lower.contains("macos") && lower.ends_with(".dmg"),
            _ => lower.contains("linux") && lower.ends_with(".run"),
        }
    };

    let exact = assets.iter().find(|a| {
        os_matches(a) && {
            let lower = a.name.to_ascii_lowercase();
            arch_tokens.iter().any(|token| lower.contains(token))
        }
    });
    if exact.is_some() {
        return exact;
    }

    if os == "macos"
        && let Some(universal) = assets
            .iter()
            .find(|a| os_matches(a) && a.name.to_ascii_lowercase().contains("universal"))
    {
        return Some(universal);
    }

    const ALL_ARCH_TAGS: &[&str] = &[
        "-x64-", "x86_64", "amd64", "-arm64-", "aarch64", "arm64", "-x86-", "i686",
    ];
    assets.iter().find(|a| {
        os_matches(a) && {
            let lower = a.name.to_ascii_lowercase();
            !ALL_ARCH_TAGS.iter().any(|tag| lower.contains(tag))
        }
    })
}

pub fn select_checksums_asset(assets: &[ReleaseAsset]) -> Option<&ReleaseAsset> {
    assets.iter().find(|a| a.name == "SHA256SUMS.txt")
}

pub fn parse_sha256_manifest_entry(manifest: &str, asset_name: &str) -> Option<String> {
    lajufile_core::checksum::parse_sha256_manifest_entry(manifest, asset_name)
}

#[cfg(windows)]
fn authenticode_thumbprint(path: &Path) -> Result<Option<String>, String> {
    let mut cmd = std::process::Command::new("powershell.exe");
    crate::tools::no_window(&mut cmd);
    // Clear inherited PSModulePath (e.g. from pwsh 7) so Windows PowerShell 5.1 loads
    // its built-in Microsoft.PowerShell.Security module cleanly.
    cmd.env_remove("PSModulePath")
        .env("LAJU_SIG_PATH", path)
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            "$ErrorActionPreference = 'Stop'; $s = Get-AuthenticodeSignature -LiteralPath $env:LAJU_SIG_PATH; if ($s -and $s.Status -eq 'Valid' -and $s.SignerCertificate) { Write-Output $s.SignerCertificate.Thumbprint }",
        ])
        .stdin(std::process::Stdio::null());
    let out = cmd
        .output()
        .map_err(|e| format!("Authenticode check failed to run PowerShell: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!(
            "Authenticode check exited with status {} ({stderr})",
            out.status
        ));
    }
    let tp = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok((!tp.is_empty()).then_some(tp))
}

fn verify_authenticode_if_current_signed(downloaded_path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let current_exe = std::env::current_exe()
            .map_err(|e| format!("Unable to locate current executable for signature check: {e}"))?;
        if let Some(expected_thumbprint) = authenticode_thumbprint(&current_exe)? {
            let actual = authenticode_thumbprint(downloaded_path)?;
            if !actual
                .as_deref()
                .is_some_and(|tp| tp.eq_ignore_ascii_case(&expected_thumbprint))
            {
                return Err(
                    "Downloaded installer failed Authenticode signature verification".to_string(),
                );
            }
        }
    }
    #[cfg(not(windows))]
    let _ = downloaded_path;
    Ok(())
}

pub fn verify_downloaded_installer(path: &Path, expected_sha256: &str) -> Result<(), String> {
    let actual_sha256 =
        lajufile_core::checksum::sha256_file(path).map_err(|e| format!("Checksum error: {e}"))?;
    if !actual_sha256.eq_ignore_ascii_case(expected_sha256) {
        return Err("Downloaded installer failed SHA-256 verification".to_string());
    }
    verify_authenticode_if_current_signed(path)?;
    if cfg!(windows) {
        let bytes = fs::read(path).map_err(|e| format!("Read installer failed: {e}"))?;
        if !bytes.starts_with(b"MZ") || crate::installer::parse_payload(&bytes).is_err() {
            return Err("Downloaded file failed Windows installer verification".to_string());
        }
    }
    Ok(())
}

fn build_update_client(
    total_timeout: Duration,
    proxy_url: Option<&str>,
) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(total_timeout)
        .user_agent(concat!("LajuFile/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 8 {
                return attempt.stop();
            }
            if let Err(msg) = validate_update_download_url(attempt.url().as_str()) {
                return attempt.error(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    msg,
                ));
            }
            attempt.follow()
        }));
    if let Some(proxy) = proxy_url.map(str::trim).filter(|s| !s.is_empty()) {
        let parsed = reqwest::Proxy::all(proxy).map_err(|e| format!("Invalid proxy URL: {e}"))?;
        builder = builder.proxy(parsed);
    }
    builder
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))
}

pub fn spawn_check(tx: mpsc::Sender<UpdateEvent>, proxy_url: Option<String>) {
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => {
                let _ = tx.send(UpdateEvent::Checked(Err(e.to_string())));
                return;
            }
        };
        let res = rt.block_on(fetch_latest_release(proxy_url.as_deref()));
        let _ = tx.send(UpdateEvent::Checked(res));
    });
}

fn validate_github_release_page_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Ok(url) = reqwest::Url::parse(trimmed)
        && url.scheme() == "https"
        && url
            .host_str()
            .is_some_and(|h| h.eq_ignore_ascii_case("github.com"))
    {
        return url.to_string();
    }
    GITHUB_RELEASES_PAGE.to_string()
}

async fn fetch_latest_release(proxy_url: Option<&str>) -> Result<UpdateCheck, String> {
    let url = validate_update_download_url(GITHUB_LATEST_API)?;
    let client = build_update_client(Duration::from_secs(20), proxy_url)?;
    let mut resp = client
        .get(url)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GitHub returned HTTP {}", resp.status().as_u16()));
    }
    let bytes = read_bounded_bytes(&mut resp, 512 * 1024, "GitHub release metadata").await?;
    let release: GitHubRelease =
        serde_json::from_slice(&bytes).map_err(|e| format!("Invalid GitHub JSON: {e}"))?;

    let current = env!("CARGO_PKG_VERSION").to_string();
    let version = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    let has_update = is_newer_version(&current, &release.tag_name);
    let asset = select_asset_for_platform(&release.assets);
    let checksums_url = select_checksums_asset(&release.assets)
        .and_then(|a| validate_update_download_url(&a.browser_download_url).ok())
        .map(|u| u.to_string());
    let release_url = validate_github_release_page_url(&release.html_url);
    let notes = release
        .body
        .unwrap_or_default()
        .lines()
        .take(16)
        .collect::<Vec<_>>()
        .join("\n");

    Ok(UpdateCheck {
        current,
        latest: UpdateInfo {
            tag: release.tag_name,
            version,
            notes,
            release_url,
            asset_name: asset.map(|a| a.name.clone()),
            asset_url: asset.map(|a| a.browser_download_url.clone()),
            asset_size: asset.and_then(|a| a.size),
            checksums_url,
        },
        has_update,
    })
}

pub fn spawn_download(
    asset_url: String,
    asset_name: String,
    checksums_url: Option<String>,
    proxy_url: Option<String>,
    tx: mpsc::Sender<UpdateEvent>,
) {
    std::thread::spawn(move || {
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(e) => {
                let _ = tx.send(UpdateEvent::ReadyToApply(Err(e.to_string())));
                return;
            }
        };
        let res = rt.block_on(download_installer(
            &asset_url,
            &asset_name,
            checksums_url.as_deref(),
            proxy_url.as_deref(),
            &tx,
        ));
        let _ = tx.send(UpdateEvent::ReadyToApply(res));
    });
}

async fn fetch_expected_sha256(
    checksums_url: &str,
    asset_name: &str,
    proxy_url: Option<&str>,
) -> Result<String, String> {
    let url = validate_update_download_url(checksums_url)?;
    let client = build_update_client(Duration::from_secs(20), proxy_url)?;
    let mut resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Checksum manifest fetch failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Checksum manifest fetch failed: {e}"))?;
    let bytes = read_bounded_bytes(&mut resp, 128 * 1024, "Checksum manifest").await?;
    if let Some(pubkey_hex) = PINNED_UPDATE_PUBKEY_HEX
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let sig_url = validate_update_download_url(&format!("{checksums_url}.sig"))?;
        let mut sig_resp = client
            .get(sig_url)
            .send()
            .await
            .map_err(|e| format!("Signature fetch failed: {e}"))?
            .error_for_status()
            .map_err(|e| format!("Signature fetch failed: {e}"))?;
        let sig_bytes = read_bounded_bytes(&mut sig_resp, 1024, "Checksum signature").await?;
        verify_manifest_ed25519(&bytes, &sig_bytes, pubkey_hex)?;
    }
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| "Checksum manifest is not valid UTF-8".to_string())?;
    parse_sha256_manifest_entry(text, asset_name)
        .ok_or_else(|| format!("SHA256SUMS.txt does not list {asset_name}"))
}

async fn download_installer(
    asset_url: &str,
    asset_name: &str,
    checksums_url: Option<&str>,
    proxy_url: Option<&str>,
    tx: &mpsc::Sender<UpdateEvent>,
) -> Result<PathBuf, String> {
    let manifest_url = checksums_url
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            "Release is missing SHA256SUMS.txt verification manifest — download manually from GitHub Releases"
                .to_string()
        })?;
    let expected_sha256 = fetch_expected_sha256(manifest_url, asset_name, proxy_url).await?;
    let url = validate_update_download_url(asset_url)?;
    let safe_name = lajufile_core::naming::sanitize_file_name(asset_name);
    let update_dir = lajufile_core::paths::data_dir().join("updates");
    lajufile_core::paths::ensure_private_dir(&update_dir)
        .map_err(|e| format!("Update directory error: {e}"))?;
    let target = update_dir.join(format!("lajufile-update-{safe_name}"));
    let part = update_dir.join(format!("lajufile-update-{safe_name}.part"));

    let client = build_update_client(Duration::from_secs(600), proxy_url)?;
    let mut resp = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Download failed: {e}"))?;

    const MAX_INSTALLER_BYTES: u64 = 512 * 1024 * 1024;
    let total = resp.content_length();
    if total.is_some_and(|len| len > MAX_INSTALLER_BYTES) {
        return Err("Installer exceeds maximum allowed download size".to_string());
    }
    let mut file = fs::File::create(&part).map_err(|e| format!("Temp file error: {e}"))?;
    let mut downloaded = 0_u64;
    let mut last_send = Instant::now();
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Download stream error: {e}"))?
    {
        downloaded = downloaded.saturating_add(chunk.len() as u64);
        if downloaded > MAX_INSTALLER_BYTES {
            drop(file);
            let _ = fs::remove_file(&part);
            return Err("Installer exceeded maximum allowed download size".to_string());
        }
        file.write_all(&chunk)
            .map_err(|e| format!("Write error: {e}"))?;
        if last_send.elapsed() >= Duration::from_millis(80) {
            let _ = tx.send(UpdateEvent::DownloadProgress { downloaded, total });
            last_send = Instant::now();
        }
    }
    file.flush().map_err(|e| format!("Flush error: {e}"))?;
    drop(file);
    let _ = tx.send(UpdateEvent::DownloadProgress { downloaded, total });

    if downloaded < 1024 {
        let _ = fs::remove_file(&part);
        return Err("Downloaded installer is unexpectedly small or empty".to_string());
    }
    if let Err(err) = verify_downloaded_installer(&part, &expected_sha256) {
        let _ = fs::remove_file(&part);
        return Err(err);
    }
    let _ = fs::remove_file(&target);
    fs::rename(&part, &target).map_err(|e| format!("Finalize error: {e}"))?;
    Ok(target)
}

/// Launches the downloaded installer and returns `true` when LajuFile should exit
/// so the silent upgrader can overwrite the running executable cleanly.
pub fn launch_installer_and_update(installer_path: &Path) -> Result<bool, String> {
    if is_msix_packaged() {
        return Err(
            "Updates for Microsoft Store installations are managed by Microsoft Store.".to_string(),
        );
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(installer_path)
            .spawn()
            .map_err(|e| format!("Could not open disk image: {e}"))?;
        Ok(false)
    }

    #[cfg(not(target_os = "macos"))]
    {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(meta) = fs::metadata(installer_path) {
                let mut perms = meta.permissions();
                perms.set_mode(0o755);
                let _ = fs::set_permissions(installer_path, perms);
            }
        }
        let install_dir = std::env::current_exe()
            .ok()
            .and_then(|p| {
                let is_installed = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case(APP_BIN));
                is_installed
                    .then(|| p.parent().map(Path::to_path_buf))
                    .flatten()
            })
            .unwrap_or_else(crate::installer::default_install_dir);

        std::process::Command::new(installer_path)
            .args(["--silent", "--relaunch", "--dir"])
            .arg(&install_dir)
            .spawn()
            .map_err(|e| format!("Failed to start installer: {e}"))?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_parsing_and_comparison_work() {
        assert_eq!(parse_semver("v1.0.1"), Some((1, 0, 1)));
        assert_eq!(parse_semver("1.2.3-beta.1"), Some((1, 2, 3)));
        assert!(is_newer_version("1.0.0", "v1.0.1"));
        assert!(is_newer_version("1.0.1", "v1.1.0"));
        assert!(!is_newer_version("1.0.1", "v1.0.1"));
        assert!(!is_newer_version("1.1.0", "v1.0.9"));
    }

    #[test]
    fn update_url_rejects_untrusted_or_http_hosts() {
        assert!(validate_update_download_url(GITHUB_LATEST_API).is_ok());
        assert!(
            validate_update_download_url(
                "https://objects.githubusercontent.com/github-production-release-asset/foo.exe"
            )
            .is_ok()
        );
        assert!(validate_update_download_url("http://github.com/nuellpr/LajuFile").is_err());
        assert!(validate_update_download_url("https://evil.example.com/payload.exe").is_err());
    }

    #[test]
    fn select_asset_matches_current_platform() {
        let assets = vec![
            ReleaseAsset {
                name: "LajuFile-v1.0.1-windows-x64-setup.exe".into(),
                browser_download_url: "https://github.com/x.exe".into(),
                size: Some(100),
            },
            ReleaseAsset {
                name: "LajuFile-v1.0.1-linux-x64-setup.run".into(),
                browser_download_url: "https://github.com/x.run".into(),
                size: Some(100),
            },
            ReleaseAsset {
                name: "LajuFile-v1.0.1-linux-arm64-setup.run".into(),
                browser_download_url: "https://github.com/x-arm64.run".into(),
                size: Some(100),
            },
            ReleaseAsset {
                name: "LajuFile-v1.0.1-macos-x64-setup.dmg".into(),
                browser_download_url: "https://github.com/x-x64.dmg".into(),
                size: Some(100),
            },
            ReleaseAsset {
                name: "LajuFile-v1.0.1-macos-arm64-setup.dmg".into(),
                browser_download_url: "https://github.com/x-arm64.dmg".into(),
                size: Some(100),
            },
        ];
        if let Some(picked) = select_asset_for_platform(&assets) {
            if cfg!(windows) {
                assert!(picked.name.ends_with(".exe"));
            } else if cfg!(target_os = "macos") {
                assert!(picked.name.ends_with(".dmg"));
            } else {
                assert!(picked.name.ends_with(".run"));
            }
        }
        assert_eq!(
            select_asset_for_target(&assets, "macos", "aarch64").map(|a| a.name.as_str()),
            Some("LajuFile-v1.0.1-macos-arm64-setup.dmg")
        );
        assert_eq!(
            select_asset_for_target(&assets, "macos", "x86_64").map(|a| a.name.as_str()),
            Some("LajuFile-v1.0.1-macos-x64-setup.dmg")
        );
        assert_eq!(
            select_asset_for_target(&assets, "linux", "aarch64").map(|a| a.name.as_str()),
            Some("LajuFile-v1.0.1-linux-arm64-setup.run")
        );
        assert_eq!(select_asset_for_target(&assets, "windows", "aarch64"), None);
    }

    #[test]
    fn sha256_manifest_parser_handles_standard_binary_and_dot_slash_formats() {
        let manifest = "\
# Release checksums
malformed-single-token
AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA  LajuFile-v1.0.5-windows-x64-setup.exe
bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb *./LajuFile-v1.0.5-linux-x64-setup.run
invalidhash  broken.exe
cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc  other.dmg
";
        assert_eq!(
            parse_sha256_manifest_entry(manifest, "LajuFile-v1.0.5-windows-x64-setup.exe")
                .as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
        assert_eq!(
            parse_sha256_manifest_entry(manifest, "LajuFile-v1.0.5-linux-x64-setup.run").as_deref(),
            Some("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")
        );
        assert_eq!(parse_sha256_manifest_entry(manifest, "broken.exe"), None);
        assert_eq!(parse_sha256_manifest_entry(manifest, "missing.exe"), None);
    }

    #[test]
    fn verify_downloaded_installer_rejects_hash_mismatch_and_invalid_payload() {
        let dir = tempfile::tempdir().unwrap();
        let file_path = dir.path().join("setup.exe");

        let mut exe_bytes = b"MZ_STUB".to_vec();
        let payload = crate::installer::pack_entries(&[("lajufile.exe", b"app")]).unwrap();
        exe_bytes.extend_from_slice(&payload);
        fs::write(&file_path, &exe_bytes).unwrap();

        let digest = lajufile_core::checksum::sha256_file(&file_path).unwrap();
        assert!(verify_downloaded_installer(&file_path, &digest).is_ok());

        let wrong_digest = "0".repeat(64);
        let err = verify_downloaded_installer(&file_path, &wrong_digest).unwrap_err();
        assert!(err.contains("SHA-256"), "unexpected error: {err}");

        if cfg!(windows) {
            let invalid_path = dir.path().join("bad-setup.exe");
            fs::write(&invalid_path, b"MZnot-a-valid-installer").unwrap();
            let bad_digest = lajufile_core::checksum::sha256_file(&invalid_path).unwrap();
            assert!(verify_downloaded_installer(&invalid_path, &bad_digest).is_err());
        }
    }

    #[test]
    fn release_checksum_manifest_is_required_for_download() {
        let info = UpdateInfo {
            tag: "v1.0.5".into(),
            version: "1.0.5".into(),
            notes: String::new(),
            release_url: GITHUB_RELEASES_PAGE.into(),
            asset_name: Some("LajuFile-v1.0.5-windows-x64-setup.exe".into()),
            asset_url: Some("https://github.com/nuellpr/LajuFile/releases/download/v1.0.5/LajuFile-v1.0.5-windows-x64-setup.exe".into()),
            asset_size: Some(1024),
            checksums_url: None,
        };
        assert!(info.checksums_url.is_none());

        let assets = vec![
            ReleaseAsset {
                name: "LajuFile-v1.0.5-windows-x64-setup.exe".into(),
                browser_download_url: "https://github.com/x.exe".into(),
                size: Some(100),
            },
            ReleaseAsset {
                name: "SHA256SUMS.txt".into(),
                browser_download_url: "https://github.com/SHA256SUMS.txt".into(),
                size: Some(256),
            },
        ];
        assert_eq!(
            select_checksums_asset(&assets).map(|a| a.browser_download_url.as_str()),
            Some("https://github.com/SHA256SUMS.txt")
        );

        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let (tx, _rx) = mpsc::channel();
        let err = rt
            .block_on(download_installer(
                info.asset_url.as_deref().unwrap(),
                info.asset_name.as_deref().unwrap(),
                info.checksums_url.as_deref(),
                None,
                &tx,
            ))
            .unwrap_err();
        assert!(err.contains("SHA256SUMS.txt"), "unexpected err: {err}");
    }

    #[test]
    fn msix_exe_detection_matches_store_package_layout() {
        let dir = tempfile::tempdir().unwrap();
        let standalone = dir.path().join("lajufile.exe");
        fs::write(&standalone, b"stub").unwrap();
        assert!(!is_msix_exe_path(&standalone));

        assert!(is_msix_exe_path(Path::new(
            r"C:\Program Files\WindowsApps\ImanuelWallep.LajuFile_2.0.3.0_x64__abc\lajufile.exe"
        )));

        fs::write(dir.path().join("AppxManifest.xml"), b"<Package/>").unwrap();
        assert!(is_msix_exe_path(&standalone));
    }

    #[test]
    fn release_page_url_must_be_https_github() {
        assert_eq!(
            validate_github_release_page_url(
                "https://github.com/nuellpr/LajuFile/releases/tag/v2.0.3"
            ),
            "https://github.com/nuellpr/LajuFile/releases/tag/v2.0.3"
        );
        assert_eq!(
            validate_github_release_page_url("https://evil.example/phish"),
            GITHUB_RELEASES_PAGE
        );
        assert_eq!(
            validate_github_release_page_url("http://github.com/nuellpr/LajuFile"),
            GITHUB_RELEASES_PAGE
        );
    }

    #[cfg(windows)]
    #[test]
    fn authenticode_check_handles_unsigned_binaries() {
        let dir = tempfile::tempdir().unwrap();
        let unsigned = dir.path().join("unsigned.exe");
        fs::write(&unsigned, b"MZnot-signed").unwrap();
        assert_eq!(authenticode_thumbprint(&unsigned), Ok(None));
        assert!(verify_authenticode_if_current_signed(&unsigned).is_ok());
    }

    #[test]
    fn ed25519_manifest_verification_accepts_valid_and_rejects_tampered() {
        use ed25519_dalek::{Signer, SigningKey};

        let signing_key = SigningKey::from_bytes(&[7u8; 32]);
        let pubkey_hex = hex::encode(signing_key.verifying_key().to_bytes());
        let manifest = b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  LajuFile-Setup.exe\n";
        let sig = signing_key.sign(manifest);
        let sig_bytes = sig.to_bytes();
        let sig_hex = hex::encode(sig_bytes);

        assert!(verify_manifest_ed25519(manifest, &sig_bytes, &pubkey_hex).is_ok());
        assert!(verify_manifest_ed25519(manifest, sig_hex.as_bytes(), &pubkey_hex).is_ok());
        assert!(verify_manifest_ed25519(b"tampered", &sig_bytes, &pubkey_hex).is_err());
        assert!(verify_manifest_ed25519(manifest, &[0u8; 64], &pubkey_hex).is_err());
    }
}
