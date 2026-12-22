//! Pemeriksaan pembaruan dan pemasangan mandiri (*in-app self-update*) aplikasi desktop.
//!
//! Seluruh operasi jaringan dan disk di modul ini bersifat blocking dan harus dijalankan
//! dari thread latar agar antarmuka pengguna tidak tertahan.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::RngCore;
use reqwest::blocking::Client;
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// URL bawaan manifest rilis terbaru pada repository publik GitHub.
pub const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/dzkrii/manajemen-fotocopy-desktop/releases/latest/download/latest.json";

/// Halaman rilis bawaan sebagai rujukan bila pengguna ingin membuka rilis di browser.
pub const DEFAULT_RELEASES_PAGE_URL: &str =
    "https://github.com/dzkrii/manajemen-fotocopy-desktop/releases/latest";

/// Public key Ed25519 bawaan yang ditanam saat compile lewat `FOTOCOPY_UPDATE_PUBKEY`.
///
/// Nilai ini otomatis diturunkan oleh workflow GitHub Actions dari secret `UPDATE_SIGNING_KEY`,
/// atau dapat diisi secara eksplisit saat membangun rilis lokal.
pub const EMBEDDED_UPDATE_PUBKEY: Option<&str> = option_env!("FOTOCOPY_UPDATE_PUBKEY");

const SIGNING_DOMAIN: &str = "fotocopy-update-v1";
const HTTP_CHECK_TIMEOUT_SECS: u64 = 10;
const HTTP_DOWNLOAD_TIMEOUT_SECS: u64 = 300;
const DOWNLOAD_CHUNK_BYTES: usize = 64 * 1024;

/// Aset biner untuk satu platform OS/arsitektur di dalam `latest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlatformAsset {
    pub url: String,
    pub sha256: String,
    pub signature: String,
    #[serde(default)]
    pub size_bytes: Option<u64>,
}

/// Format berkas `latest.json` yang diunggah ke GitHub Releases.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub version: String,
    #[serde(default)]
    pub released_at: Option<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub release_url: Option<String>,
    pub platforms: BTreeMap<String, PlatformAsset>,
}

/// Informasi pembaruan yang siap ditampilkan ke pengguna atau diunduh.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AvailableUpdate {
    pub current_version: String,
    pub version: String,
    pub released_at: Option<String>,
    pub notes: String,
    pub release_url: String,
    pub platform: String,
    pub asset: PlatformAsset,
    /// Menandakan apakah public key Ed25519 tersedia sehingga pemasangan in-app terverifikasi siap jalan.
    pub signature_configured: bool,
}

/// Hasil pemeriksaan pembaruan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckResult {
    UpToDate {
        current_version: String,
        latest_version: String,
    },
    Available(AvailableUpdate),
}

/// Progres unduhan berkas pembaruan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DownloadProgress {
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
}

impl DownloadProgress {
    /// Persentase progres dalam rentang `0.0..=1.0` bila ukuran total diketahui.
    pub fn fraction(&self) -> Option<f32> {
        let total = self.total_bytes?;
        if total == 0 {
            return None;
        }
        Some((self.downloaded_bytes as f64 / total as f64).clamp(0.0, 1.0) as f32)
    }
}

/// Konfigurasi sumber manifest dan public key verifikasi Ed25519.
#[derive(Debug, Clone)]
pub struct UpdateConfig {
    pub manifest_url: String,
    pub public_key_b64: Option<String>,
    pub platform_override: Option<String>,
    pub allow_insecure_local: bool,
}

impl Default for UpdateConfig {
    fn default() -> Self {
        let manifest_url = std::env::var("FOTOCOPY_UPDATE_MANIFEST_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_MANIFEST_URL.to_string());
        let public_key_b64 = EMBEDDED_UPDATE_PUBKEY
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);
        Self {
            manifest_url,
            public_key_b64,
            platform_override: None,
            allow_insecure_local: false,
        }
    }
}

/// Mengembalikan pengenal platform biner untuk target kompilasi saat ini.
pub fn current_platform() -> Option<&'static str> {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        Some("windows-x86_64")
    }
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    {
        Some("linux-x86_64")
    }
    #[cfg(not(any(
        all(target_os = "windows", target_arch = "x86_64"),
        all(target_os = "linux", target_arch = "x86_64")
    )))]
    {
        None
    }
}

/// Payload kanonik yang ditandatangani Ed25519 agar hash terikat pada versi dan platform.
pub fn signing_payload(version: &str, platform: &str, sha256_hex: &str) -> String {
    format!(
        "{SIGNING_DOMAIN}\n{}\n{}\n{}",
        version.trim(),
        platform.trim(),
        sha256_hex.trim().to_ascii_lowercase()
    )
}

/// Menghasilkan pasangan kunci Ed25519 baru dalam format base64: `(public_key_b64, private_key_b64)`.
pub fn generate_keypair() -> (String, String) {
    let mut seed = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut seed);
    let signing = SigningKey::from_bytes(&seed);
    let verifying = signing.verifying_key();
    (
        BASE64.encode(verifying.to_bytes()),
        BASE64.encode(signing.to_bytes()),
    )
}

/// Menurunkan public key Ed25519 (base64) dari private key 32-byte (base64).
pub fn derive_public_key(private_key_b64: &str) -> Result<String, String> {
    let signing = parse_signing_key(private_key_b64)?;
    Ok(BASE64.encode(signing.verifying_key().to_bytes()))
}

/// Menandatangani metadata biner `(version, platform, sha256_hex)` dengan private key Ed25519.
pub fn sign_payload(
    private_key_b64: &str,
    version: &str,
    platform: &str,
    sha256_hex: &str,
) -> Result<String, String> {
    let signing = parse_signing_key(private_key_b64)?;
    let msg = signing_payload(version, platform, sha256_hex);
    let sig = signing.sign(msg.as_bytes());
    Ok(BASE64.encode(sig.to_bytes()))
}

/// Memverifikasi tanda tangan Ed25519 terhadap `(version, platform, sha256_hex)`.
pub fn verify_signature(
    public_key_b64: &str,
    version: &str,
    platform: &str,
    sha256_hex: &str,
    signature_b64: &str,
) -> Result<(), String> {
    let verifying = parse_verifying_key(public_key_b64)?;
    let sig_bytes = BASE64
        .decode(signature_b64.trim())
        .map_err(|_| "Tanda tangan pembaruan tidak valid (format base64 rusak).".to_string())?;
    let sig_arr: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| "Panjang tanda tangan pembaruan tidak valid.".to_string())?;
    let sig = Signature::from_bytes(&sig_arr);
    let msg = signing_payload(version, platform, sha256_hex);
    verifying
        .verify(msg.as_bytes(), &sig)
        .map_err(|_| "Verifikasi tanda tangan Ed25519 gagal: berkas pembaruan tidak tepercaya.".to_string())
}

/// Menghitung hash SHA-256 (lowercase hex) serta ukuran berkas dalam byte.
pub fn compute_file_sha256(path: &Path) -> Result<(String, u64), String> {
    let mut file = File::open(path).map_err(|e| format!("Gagal membuka berkas: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; DOWNLOAD_CHUNK_BYTES];
    let mut total = 0u64;
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Gagal membaca berkas: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        total += n as u64;
    }
    Ok((hex_lower(&hasher.finalize()), total))
}

fn parse_signing_key(private_key_b64: &str) -> Result<SigningKey, String> {
    let raw = BASE64
        .decode(private_key_b64.trim())
        .map_err(|_| "Private key Ed25519 bukan base64 yang valid.".to_string())?;
    let arr: [u8; 32] = raw
        .try_into()
        .map_err(|_| "Private key Ed25519 harus tepat 32 byte.".to_string())?;
    Ok(SigningKey::from_bytes(&arr))
}

fn parse_verifying_key(public_key_b64: &str) -> Result<VerifyingKey, String> {
    let raw = BASE64
        .decode(public_key_b64.trim())
        .map_err(|_| "Public key pembaruan tidak valid.".to_string())?;
    let arr: [u8; 32] = raw
        .try_into()
        .map_err(|_| "Panjang public key pembaruan tidak valid.".to_string())?;
    VerifyingKey::from_bytes(&arr).map_err(|_| "Public key Ed25519 tidak valid.".to_string())
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn validate_url(url_str: &str, allow_insecure_local: bool) -> Result<(), String> {
    let parsed =
        url::Url::parse(url_str).map_err(|_| "URL pembaruan tidak valid.".to_string())?;
    match parsed.scheme() {
        "https" => Ok(()),
        "http" if allow_insecure_local => {
            let host = parsed.host_str().unwrap_or("");
            if matches!(host, "127.0.0.1" | "localhost" | "::1") {
                Ok(())
            } else {
                Err("URL pembaruan harus menggunakan HTTPS.".to_string())
            }
        }
        _ => Err("URL pembaruan harus menggunakan HTTPS.".to_string()),
    }
}

fn build_http_client(current_version: &str, timeout_secs: u64) -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(format!("manajemen-fotocopy/{current_version}"))
        .build()
        .map_err(|e| format!("Gagal menyiapkan klien jaringan: {e}"))
}

fn parse_semver(raw: &str) -> Result<Version, String> {
    let normalized = raw.trim().trim_start_matches('v');
    Version::parse(normalized)
        .map_err(|_| format!("Format versi tidak valid: '{raw}'"))
}

/// Memeriksa ketersediaan pembaruan dari URL manifest.
pub fn check_for_updates(
    current_version: &str,
    config: &UpdateConfig,
) -> Result<UpdateCheckResult, String> {
    let current = parse_semver(current_version)?;
    validate_url(&config.manifest_url, config.allow_insecure_local)?;

    let client = build_http_client(current_version, HTTP_CHECK_TIMEOUT_SECS)?;
    let resp = client
        .get(&config.manifest_url)
        .send()
        .map_err(|e| format!("Gagal memeriksa pembaruan: {e}"))?;

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(UpdateCheckResult::UpToDate {
            current_version: current.to_string(),
            latest_version: current.to_string(),
        });
    }
    if !resp.status().is_success() {
        return Err(format!(
            "Server pembaruan mengembalikan status {}.",
            resp.status().as_u16()
        ));
    }

    let manifest: UpdateManifest = resp
        .json()
        .map_err(|e| format!("Format manifest pembaruan tidak valid: {e}"))?;

    evaluate_manifest(&current, manifest, config)
}

/// Mengevaluasi `UpdateManifest` terhadap versi saat ini dan platform aktif.
pub fn evaluate_manifest(
    current: &Version,
    manifest: UpdateManifest,
    config: &UpdateConfig,
) -> Result<UpdateCheckResult, String> {
    let remote = parse_semver(&manifest.version)?;
    if remote <= *current {
        return Ok(UpdateCheckResult::UpToDate {
            current_version: current.to_string(),
            latest_version: remote.to_string(),
        });
    }

    let platform = match &config.platform_override {
        Some(p) => p.as_str(),
        None => current_platform()
            .ok_or_else(|| "Pembaruan otomatis belum mendukung sistem operasi ini.".to_string())?,
    };

    let asset = manifest.platforms.get(platform).cloned().ok_or_else(|| {
        format!(
            "Rilis v{remote} belum menyediakan berkas untuk platform {platform}."
        )
    })?;

    validate_url(&asset.url, config.allow_insecure_local)?;

    let signature_configured = config
        .public_key_b64
        .as_deref()
        .is_some_and(|pk| parse_verifying_key(pk).is_ok());

    let release_url = manifest
        .release_url
        .filter(|u| !u.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_RELEASES_PAGE_URL.to_string());

    Ok(UpdateCheckResult::Available(AvailableUpdate {
        current_version: current.to_string(),
        version: remote.to_string(),
        released_at: manifest.released_at,
        notes: manifest.notes,
        release_url,
        platform: platform.to_string(),
        asset,
        signature_configured,
    }))
}

struct TempFileGuard {
    path: PathBuf,
    keep: bool,
}

impl TempFileGuard {
    fn new(path: PathBuf) -> Self {
        Self { path, keep: false }
    }
    fn persist(mut self) -> PathBuf {
        self.keep = true;
        self.path.clone()
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if !self.keep {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Mengunduh berkas pembaruan ke `staging_dir`, memverifikasi SHA-256 dan tanda tangan Ed25519.
///
/// Jika verifikasi gagal, berkas sementara otomatis dihapus dan dikembalikan galat.
pub fn download_and_verify<F>(
    update: &AvailableUpdate,
    staging_dir: &Path,
    config: &UpdateConfig,
    mut on_progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(DownloadProgress),
{
    let public_key = config
        .public_key_b64
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            "Kunci verifikasi Ed25519 belum tertanam pada build ini. Unduh rilis secara manual dari GitHub Releases.".to_string()
        })?;
    parse_verifying_key(public_key)?;
    validate_url(&update.asset.url, config.allow_insecure_local)?;

    fs::create_dir_all(staging_dir)
        .map_err(|e| format!("Gagal membuat folder sementara pembaruan: {e}"))?;

    let ext = if update.platform.starts_with("windows") {
        ".exe"
    } else {
        ""
    };
    let tmp_path = staging_dir.join(format!("fotocopy-update-{}{ext}.part", update.version));
    let guard = TempFileGuard::new(tmp_path.clone());

    let client = build_http_client(&update.current_version, HTTP_DOWNLOAD_TIMEOUT_SECS)?;
    let mut resp = client
        .get(&update.asset.url)
        .send()
        .map_err(|e| format!("Gagal mengunduh berkas pembaruan: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!(
            "Unduhan pembaruan gagal dengan status {}.",
            resp.status().as_u16()
        ));
    }

    let total_bytes = resp.content_length().or(update.asset.size_bytes);
    let mut file = File::create(&tmp_path)
        .map_err(|e| format!("Gagal membuat berkas sementara pembaruan: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; DOWNLOAD_CHUNK_BYTES];
    let mut downloaded = 0u64;

    on_progress(DownloadProgress {
        downloaded_bytes: 0,
        total_bytes,
    });

    loop {
        let n = resp
            .read(&mut buf)
            .map_err(|e| format!("Koneksi terputus saat mengunduh pembaruan: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Gagal menulis berkas pembaruan: {e}"))?;
        hasher.update(&buf[..n]);
        downloaded += n as u64;
        on_progress(DownloadProgress {
            downloaded_bytes: downloaded,
            total_bytes,
        });
    }
    file.flush()
        .map_err(|e| format!("Gagal menyelesaikan penulisan berkas pembaruan: {e}"))?;
    drop(file);

    let computed_sha256 = hex_lower(&hasher.finalize());
    let expected_sha256 = update.asset.sha256.trim().to_ascii_lowercase();
    if computed_sha256 != expected_sha256 {
        return Err(
            "Verifikasi SHA-256 gagal: berkas pembaruan rusak atau tidak cocok dengan manifest."
                .to_string(),
        );
    }

    verify_signature(
        public_key,
        &update.version,
        &update.platform,
        &computed_sha256,
        &update.asset.signature,
    )?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = fs::Permissions::from_mode(0o755);
        fs::set_permissions(&tmp_path, perms)
            .map_err(|e| format!("Gagal menetapkan izin eksekusi berkas pembaruan: {e}"))?;
    }

    Ok(guard.persist())
}

/// Mengganti biner aplikasi yang sedang berjalan dengan berkas terverifikasi menggunakan `self-replace`.
pub fn apply_verified_update(verified_binary: &Path) -> Result<(), String> {
    let res = self_replace::self_replace(verified_binary)
        .map_err(|e| format!("Gagal mengganti berkas aplikasi: {e}"));
    let _ = fs::remove_file(verified_binary);
    res
}

/// Menjalankan ulang executable saat ini setelah biner selesai diganti.
pub fn relaunch_current_exe() -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Lokasi executable aplikasi tidak ditemukan: {e}"))?;
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    std::process::Command::new(&exe)
        .args(args)
        .spawn()
        .map_err(|e| format!("Gagal menjalankan ulang aplikasi: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::thread;

    fn sample_manifest(version: &str, url: &str, sha256: &str, sig: &str) -> UpdateManifest {
        let mut platforms = BTreeMap::new();
        platforms.insert(
            "linux-x86_64".to_string(),
            PlatformAsset {
                url: url.to_string(),
                sha256: sha256.to_string(),
                signature: sig.to_string(),
                size_bytes: Some(12),
            },
        );
        platforms.insert(
            "windows-x86_64".to_string(),
            PlatformAsset {
                url: url.to_string(),
                sha256: sha256.to_string(),
                signature: sig.to_string(),
                size_bytes: Some(12),
            },
        );
        UpdateManifest {
            version: version.to_string(),
            released_at: Some("2026-12-22T07:30:00Z".to_string()),
            notes: "- Perbaikan kasir\n- Tambah fitur update".to_string(),
            release_url: Some(
                "https://github.com/dzkrii/manajemen-fotocopy-desktop/releases/tag/v0.2.0"
                    .to_string(),
            ),
            platforms,
        }
    }

    #[test]
    fn semver_dan_ed25519_verifikasi() {
        let (pub_key, priv_key) = generate_keypair();
        assert_eq!(derive_public_key(&priv_key).unwrap(), pub_key);

        let sha = "a".repeat(64);
        let sig = sign_payload(&priv_key, "0.2.0", "windows-x86_64", &sha).unwrap();

        verify_signature(&pub_key, "0.2.0", "windows-x86_64", &sha, &sig).unwrap();
        // Ubah versi -> harus ditolak (mencegah replay antar versi).
        assert!(verify_signature(&pub_key, "0.2.1", "windows-x86_64", &sha, &sig).is_err());
        // Ubah platform -> harus ditolak.
        assert!(verify_signature(&pub_key, "0.2.0", "linux-x86_64", &sha, &sig).is_err());
        // Ubah sha256 -> harus ditolak.
        let bad_sha = "b".repeat(64);
        assert!(verify_signature(&pub_key, "0.2.0", "windows-x86_64", &bad_sha, &sig).is_err());
        // Kunci publik berbeda -> harus ditolak.
        let (other_pub, _) = generate_keypair();
        assert!(verify_signature(&other_pub, "0.2.0", "windows-x86_64", &sha, &sig).is_err());
    }

    #[test]
    fn evaluasi_manifest_bandingkan_semver() {
        let (pub_key, priv_key) = generate_keypair();
        let sha = "0".repeat(64);
        let sig = sign_payload(&priv_key, "0.1.1", "linux-x86_64", &sha).unwrap();
        let cfg = UpdateConfig {
            manifest_url: "https://example.com/latest.json".to_string(),
            public_key_b64: Some(pub_key),
            platform_override: Some("linux-x86_64".to_string()),
            allow_insecure_local: false,
        };

        let m_newer = sample_manifest("0.1.1", "https://example.com/app", &sha, &sig);
        match evaluate_manifest(&Version::new(0, 1, 0), m_newer, &cfg).unwrap() {
            UpdateCheckResult::Available(u) => {
                assert_eq!(u.version, "0.1.1");
                assert!(u.signature_configured);
            }
            other => panic!("diharapkan Available, dapat {other:?}"),
        }

        let m_same = sample_manifest("0.1.0", "https://example.com/app", &sha, &sig);
        assert!(matches!(
            evaluate_manifest(&Version::new(0, 1, 0), m_same, &cfg).unwrap(),
            UpdateCheckResult::UpToDate { .. }
        ));

        let m_older = sample_manifest("0.0.9", "https://example.com/app", &sha, &sig);
        assert!(matches!(
            evaluate_manifest(&Version::new(0, 1, 0), m_older, &cfg).unwrap(),
            UpdateCheckResult::UpToDate { .. }
        ));
    }

    fn spawn_http_server(
        manifest_body: String,
        binary_body: Vec<u8>,
        requests: usize,
    ) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            for _ in 0..requests {
                let (mut stream, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut first_line = String::new();
                reader.read_line(&mut first_line).unwrap();
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line.trim().is_empty() {
                        break;
                    }
                }
                if first_line.starts_with("GET /latest.json") {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        manifest_body.len()
                    );
                    stream.write_all(header.as_bytes()).unwrap();
                    stream.write_all(manifest_body.as_bytes()).unwrap();
                } else if first_line.starts_with("GET /app.bin") {
                    let header = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        binary_body.len()
                    );
                    stream.write_all(header.as_bytes()).unwrap();
                    stream.write_all(&binary_body).unwrap();
                } else {
                    stream
                        .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                        .unwrap();
                }
            }
        });
        (format!("http://{addr}"), handle)
    }

    #[test]
    fn roundtrip_cek_unduh_verifikasi_dan_tolak_berkas_palsu() {
        let (pub_key, priv_key) = generate_keypair();
        let payload = b"#!/bin/sh\necho versi-baru\n".to_vec();
        let mut hasher = Sha256::new();
        hasher.update(&payload);
        let sha = hex_lower(&hasher.finalize());
        let sig = sign_payload(&priv_key, "0.2.0", "linux-x86_64", &sha).unwrap();

        let (base_url, server_handle) = {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            drop(listener);
            let _ = addr;
            // Bangun server dengan URL port sebenarnya.
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let base = format!("http://{addr}");
            let manifest = sample_manifest("0.2.0", &format!("{base}/app.bin"), &sha, &sig);
            let manifest_json = serde_json::to_string(&manifest).unwrap();
            let binary_body = payload.clone();
            let handle = thread::spawn(move || {
                for _ in 0..2 {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut reader = BufReader::new(stream.try_clone().unwrap());
                    let mut first_line = String::new();
                    reader.read_line(&mut first_line).unwrap();
                    loop {
                        let mut line = String::new();
                        reader.read_line(&mut line).unwrap();
                        if line.trim().is_empty() {
                            break;
                        }
                    }
                    if first_line.starts_with("GET /latest.json") {
                        let header = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            manifest_json.len()
                        );
                        stream.write_all(header.as_bytes()).unwrap();
                        stream.write_all(manifest_json.as_bytes()).unwrap();
                    } else {
                        let header = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            binary_body.len()
                        );
                        stream.write_all(header.as_bytes()).unwrap();
                        stream.write_all(&binary_body).unwrap();
                    }
                }
            });
            (base, handle)
        };

        let cfg = UpdateConfig {
            manifest_url: format!("{base_url}/latest.json"),
            public_key_b64: Some(pub_key.clone()),
            platform_override: Some("linux-x86_64".to_string()),
            allow_insecure_local: true,
        };

        let check = check_for_updates("0.1.0", &cfg).unwrap();
        let avail = match check {
            UpdateCheckResult::Available(u) => u,
            other => panic!("diharapkan Available, dapat {other:?}"),
        };

        let staging = tempfile::tempdir().unwrap();
        let mut seen_progress = Vec::new();
        let verified_path = download_and_verify(&avail, staging.path(), &cfg, |p| {
            seen_progress.push(p);
        })
        .unwrap();
        assert!(verified_path.exists());
        assert_eq!(fs::read(&verified_path).unwrap(), payload);
        assert!(seen_progress.last().unwrap().downloaded_bytes == payload.len() as u64);
        server_handle.join().unwrap();

        // Uji penolakan jika berkas yang dikirim server tidak cocok dengan SHA-256.
        let (bad_base, bad_handle) = spawn_http_server(
            "{}".to_string(),
            b"berkas-yang-dimodifikasi".to_vec(),
            1,
        );
        let mut tampered_avail = avail.clone();
        tampered_avail.asset.url = format!("{bad_base}/app.bin");
        let err = download_and_verify(&tampered_avail, staging.path(), &cfg, |_| {}).unwrap_err();
        assert!(err.contains("SHA-256"));
        bad_handle.join().unwrap();
    }
}
