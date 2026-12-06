use crate::{AppDb, backup, db};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{Local, Utc};
use flate2::{Compression, read::GzDecoder, write::GzEncoder};
use rand::{RngCore, rngs::OsRng};
use reqwest::blocking::{Client, Response};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

const SCOPE: &str = "https://www.googleapis.com/auth/drive.appdata openid email";
const MAX_DOWNLOAD: u64 = 512 * 1024 * 1024;
const MAX_EXPANDED: u64 = 512 * 1024 * 1024;
const MAX_HEADER: usize = 8 * 1024;
static SIGNIN_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static ACCESS_TOKEN: OnceLock<Mutex<Option<String>>> = OnceLock::new();

#[derive(Clone)]
struct Endpoints {
    auth: String,
    token: String,
    revoke: String,
    userinfo: String,
    drive: String,
    upload: String,
}
impl Default for Endpoints {
    fn default() -> Self {
        Self {
            auth: "https://accounts.google.com/o/oauth2/v2/auth".into(),
            token: "https://oauth2.googleapis.com/token".into(),
            revoke: "https://oauth2.googleapis.com/revoke".into(),
            userinfo: "https://www.googleapis.com/oauth2/v3/userinfo".into(),
            drive: "https://www.googleapis.com/drive/v3/files".into(),
            upload: "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart".into(),
        }
    }
}
trait TokenStore: Send + Sync {
    fn get(&self) -> Option<String>;
    fn set(&self, token: &str) -> Result<(), String>;
    fn delete(&self) -> Result<(), String>;
}
struct KeyringStore;
impl TokenStore for KeyringStore {
    fn get(&self) -> Option<String> {
        keyring::Entry::new("manajemen-fotocopy-google", "refresh-token")
            .ok()?
            .get_password()
            .ok()
    }
    fn set(&self, token: &str) -> Result<(), String> {
        keyring::Entry::new("manajemen-fotocopy-google", "refresh-token")
            .map_err(|_| "Penyimpanan kredensial tidak tersedia".to_string())?
            .set_password(token)
            .map_err(|_| "Tidak dapat menyimpan token pada Windows".to_string())
    }
    fn delete(&self) -> Result<(), String> {
        let entry = keyring::Entry::new("manajemen-fotocopy-google", "refresh-token")
            .map_err(|_| "Penyimpanan kredensial tidak tersedia".to_string())?;
        match entry.delete_credential() {
            Ok(()) => Ok(()),
            Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err("Tidak dapat menghapus token dari penyimpanan Windows".into()),
        }
    }
}
#[derive(Default)]
#[cfg(test)]
struct MemoryTokenStore(Mutex<Option<String>>);
#[cfg(test)]
impl TokenStore for MemoryTokenStore {
    fn get(&self) -> Option<String> {
        self.0.lock().unwrap().clone()
    }
    fn set(&self, token: &str) -> Result<(), String> {
        *self.0.lock().unwrap() = Some(token.into());
        Ok(())
    }
    fn delete(&self) -> Result<(), String> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleStatus {
    configured: bool,
    signed_in: bool,
    email: Option<String>,
    auto_backup: bool,
    last_cloud_backup_at: Option<String>,
    last_cloud_error: Option<String>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CloudBackup {
    id: String,
    name: String,
    size_bytes: u64,
    created_at: String,
}
#[derive(Default, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct CloudPrefs {
    auto_backup: bool,
    last_cloud_backup_at: Option<String>,
    last_cloud_error: Option<String>,
    email: Option<String>,
}
#[derive(Deserialize)]
struct OAuthOverride {
    client_id: String,
    client_secret: String,
}
#[derive(Deserialize)]
struct TokenResponse {
    access_token: Option<String>,
    refresh_token: Option<String>,
    error: Option<String>,
}
#[derive(Deserialize)]
struct UserInfo {
    email: Option<String>,
}
#[derive(Deserialize)]
struct DriveList {
    files: Vec<DriveFile>,
}
#[derive(Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct DriveFile {
    id: String,
    name: String,
    size: Option<String>,
    created_time: Option<String>,
}

fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}
fn prefs_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("cloud.json"))
}
fn read_prefs_path(path: &Path) -> CloudPrefs {
    fs::read(path)
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .unwrap_or_default()
}
fn write_prefs_path(path: &Path, prefs: &CloudPrefs) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(
        path,
        serde_json::to_vec_pretty(prefs).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}
fn read_prefs(app: &AppHandle) -> CloudPrefs {
    prefs_path(app)
        .map(|p| read_prefs_path(&p))
        .unwrap_or_default()
}
fn write_prefs(app: &AppHandle, prefs: &CloudPrefs) -> Result<(), String> {
    write_prefs_path(&prefs_path(app)?, prefs)
}
fn oauth_config(app: &AppHandle) -> Option<(String, String)> {
    let p = data_dir(app).ok()?.join("google-oauth.json");
    if let Ok(raw) = fs::read(p)
        && let Ok(c) = serde_json::from_slice::<OAuthOverride>(&raw)
        && !c.client_id.is_empty()
    {
        return Some((c.client_id, c.client_secret));
    }
    Some((
        option_env!("GOOGLE_CLIENT_ID")?.to_string(),
        option_env!("GOOGLE_CLIENT_SECRET")
            .unwrap_or("")
            .to_string(),
    ))
}
fn make_client(timeout: Duration) -> Result<Client, String> {
    Client::builder()
        .timeout(timeout)
        .build()
        .map_err(|_| "Tidak dapat menyiapkan koneksi Google".into())
}
fn status_core(configured: bool, prefs: CloudPrefs, store: &dyn TokenStore) -> GoogleStatus {
    GoogleStatus {
        configured,
        signed_in: store.get().is_some(),
        email: prefs.email,
        auto_backup: prefs.auto_backup,
        last_cloud_backup_at: prefs.last_cloud_backup_at,
        last_cloud_error: prefs.last_cloud_error,
    }
}
fn token_exchange(
    client: &Client,
    endpoints: &Endpoints,
    client_id: &str,
    secret: &str,
    code: &str,
    verifier: &str,
    redirect: &str,
) -> Result<TokenResponse, String> {
    let response = client
        .post(&endpoints.token)
        .form(&[
            ("client_id", client_id),
            ("client_secret", secret),
            ("code", code),
            ("code_verifier", verifier),
            ("redirect_uri", redirect),
            ("grant_type", "authorization_code"),
        ])
        .send()
        .map_err(|_| "Gagal menghubungi Google".to_string())?;
    let parsed: TokenResponse = response
        .json()
        .map_err(|_| "Respons token Google tidak valid".to_string())?;
    if parsed.error.is_some() || parsed.access_token.is_none() {
        return Err("Google menolak proses masuk".into());
    }
    Ok(parsed)
}
fn refresh_access(
    client: &Client,
    endpoints: &Endpoints,
    client_id: &str,
    secret: &str,
    store: &dyn TokenStore,
) -> Result<String, String> {
    let token = store.get().ok_or("Masuk dengan Google terlebih dahulu")?;
    let response = client
        .post(&endpoints.token)
        .form(&[
            ("client_id", client_id),
            ("client_secret", secret),
            ("refresh_token", &token),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .map_err(|_| "Google tidak dapat dihubungi".to_string())?;
    let status = response.status();
    let body = response
        .text()
        .map_err(|_| "Respons token Google tidak valid".to_string())?;
    if !status.is_success()
        || body.contains("\"error\":\"invalid_grant\"")
        || body.contains("\"error\": \"invalid_grant\"")
    {
        if body.contains("invalid_grant") {
            let _ = store.delete();
            *ACCESS_TOKEN
                .get_or_init(|| Mutex::new(None))
                .lock()
                .unwrap() = None;
            return Err("Sesi Google telah dicabut atau kedaluwarsa. Masuk kembali.".into());
        }
        return Err("Google menolak token masuk".into());
    }
    let parsed: TokenResponse =
        serde_json::from_str(&body).map_err(|_| "Respons token Google tidak valid".to_string())?;
    let access = parsed
        .access_token
        .ok_or("Respons token Google tidak valid")?;
    *ACCESS_TOKEN
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap() = Some(access.clone());
    Ok(access)
}
fn verifier() -> String {
    let mut b = [0u8; 32];
    OsRng.fill_bytes(&mut b);
    URL_SAFE_NO_PAD.encode(b)
}
fn challenge(v: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(v.as_bytes()))
}
fn auth_url(
    endpoint: &str,
    client_id: &str,
    redirect: &str,
    state: &str,
    verifier: &str,
) -> String {
    let mut u = url::Url::parse(endpoint).expect("valid oauth endpoint");
    u.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", redirect)
        .append_pair("response_type", "code")
        .append_pair("scope", SCOPE)
        .append_pair("state", state)
        .append_pair("code_challenge", &challenge(verifier))
        .append_pair("code_challenge_method", "S256")
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent");
    u.into()
}

enum CallbackResult {
    Ignore,
    Done(Result<String, String>),
}
fn respond(stream: &mut TcpStream, status: u16, text: &str) {
    let html = format!("<!doctype html><html><body>{text}</body></html>");
    let reason = if status == 200 {
        "OK"
    } else if status == 404 {
        "Not Found"
    } else {
        "Bad Request"
    };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
        html.len()
    );
    let _ = stream.write_all(response.as_bytes());
}
fn read_request(stream: &mut TcpStream, timeout: Duration) -> Result<String, String> {
    let start = Instant::now();
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 512];
    while !bytes.windows(4).any(|w| w == b"\r\n\r\n") {
        if bytes.len() >= MAX_HEADER {
            return Err("Header callback terlalu besar".into());
        }
        if start.elapsed() >= timeout {
            return Err("Waktu baca callback habis".into());
        }
        stream
            .set_read_timeout(Some(Duration::from_millis(100)))
            .ok();
        match stream.read(&mut chunk) {
            Ok(0) => return Err("Request callback kosong".into()),
            Ok(n) => {
                bytes.extend_from_slice(&chunk[..n]);
                if bytes.len() > MAX_HEADER {
                    return Err("Header callback terlalu besar".into());
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                continue;
            }
            Err(_) => return Err("Request callback tidak dapat dibaca".into()),
        }
    }
    String::from_utf8(bytes).map_err(|_| "Request callback tidak valid".into())
}
fn callback_request(stream: &mut TcpStream, state: &str, read_timeout: Duration) -> CallbackResult {
    let request = match read_request(stream, read_timeout) {
        Ok(x) => x,
        Err(_) => {
            respond(stream, 400, "Permintaan tidak valid. Kembali ke aplikasi.");
            return CallbackResult::Ignore;
        }
    };
    let first = request.lines().next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("");
    if method != "GET" || target.is_empty() {
        respond(stream, 400, "Permintaan tidak valid. Kembali ke aplikasi.");
        return CallbackResult::Ignore;
    }
    let parsed = match url::Url::parse(&format!("http://127.0.0.1{target}")) {
        Ok(x) => x,
        Err(_) => {
            respond(stream, 404, "Kembali ke aplikasi.");
            return CallbackResult::Ignore;
        }
    };
    if parsed.path() != "/" {
        respond(stream, 404, "Kembali ke aplikasi.");
        return CallbackResult::Ignore;
    }
    let q = parsed
        .query_pairs()
        .into_owned()
        .collect::<std::collections::HashMap<_, _>>();
    if q.get("state").map(String::as_str) != Some(state) {
        respond(stream, 400, "Permintaan tidak cocok. Kembali ke aplikasi.");
        return CallbackResult::Ignore;
    }
    if let Some(error) = q.get("error") {
        let cancelled = error == "access_denied";
        respond(
            stream,
            200,
            if cancelled {
                "Masuk dibatalkan. Silakan kembali ke aplikasi."
            } else {
                "Google menolak proses masuk. Silakan kembali ke aplikasi."
            },
        );
        return CallbackResult::Done(Err(if cancelled {
            "Masuk dibatalkan"
        } else {
            "Google menolak proses masuk"
        }
        .into()));
    }
    if let Some(code) = q.get("code") {
        respond(stream, 200, "Berhasil masuk, silakan kembali ke aplikasi.");
        return CallbackResult::Done(Ok(code.clone()));
    }
    respond(stream, 400, "Callback tidak lengkap. Kembali ke aplikasi.");
    CallbackResult::Ignore
}
fn callback(listener: &TcpListener, state: &str, timeout: Duration) -> Result<String, String> {
    listener
        .set_nonblocking(true)
        .map_err(|_| "Tidak dapat membuka callback masuk".to_string())?;
    let started = Instant::now();
    loop {
        if started.elapsed() >= timeout {
            return Err("Waktu masuk habis".into());
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                if let CallbackResult::Done(result) = callback_request(
                    &mut stream,
                    state,
                    timeout.saturating_sub(started.elapsed()),
                ) {
                    return result;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(20))
            }
            Err(_) => return Err("Callback Google gagal".into()),
        }
    }
}
struct OAuthFlow<'a> {
    client: &'a Client,
    endpoints: &'a Endpoints,
    client_id: &'a str,
    secret: &'a str,
}
fn sign_in_flow<F>(
    flow: OAuthFlow<'_>,
    store: &dyn TokenStore,
    prefs_path: &Path,
    timeout: Duration,
    open_browser: F,
) -> Result<(), String>
where
    F: FnOnce(&str) -> Result<(), String>,
{
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|_| "Tidak dapat membuka callback masuk".to_string())?;
    let port = listener
        .local_addr()
        .map_err(|_| "Tidak dapat membuka callback masuk".to_string())?
        .port();
    let redirect = format!("http://127.0.0.1:{port}/");
    let verifier = verifier();
    let mut rand_state = [0; 24];
    OsRng.fill_bytes(&mut rand_state);
    let state = URL_SAFE_NO_PAD.encode(rand_state);
    open_browser(&auth_url(
        &flow.endpoints.auth,
        flow.client_id,
        &redirect,
        &state,
        &verifier,
    ))?;
    let code = callback(&listener, &state, timeout)?;
    drop(listener);
    let tokens = token_exchange(
        flow.client,
        flow.endpoints,
        flow.client_id,
        flow.secret,
        &code,
        &verifier,
        &redirect,
    )?;
    let access = tokens
        .access_token
        .ok_or("Google tidak memberikan access token")?;
    let info: UserInfo = flow
        .client
        .get(&flow.endpoints.userinfo)
        .bearer_auth(&access)
        .send()
        .map_err(|_| "Tidak dapat membaca akun Google".to_string())?
        .error_for_status()
        .map_err(|_| "Tidak dapat membaca akun Google".to_string())?
        .json()
        .map_err(|_| "Akun Google tidak valid".to_string())?;
    let email = info
        .email
        .filter(|e| !e.trim().is_empty())
        .ok_or("Google tidak memberikan alamat email")?;
    let refresh = match tokens.refresh_token {
        Some(t) => t,
        None if store.get().is_some() => store.get().unwrap(),
        None => return Err("Izin akses offline tidak diberikan, coba masuk lagi".into()),
    };
    let mut prefs = read_prefs_path(prefs_path);
    prefs.email = Some(email);
    let old = store.get();
    store.set(&refresh)?;
    if let Err(error) = write_prefs_path(prefs_path, &prefs) {
        if let Some(old) = old {
            let _ = store.set(&old);
        } else {
            let _ = store.delete();
        }
        return Err(error);
    }
    *ACCESS_TOKEN
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap() = Some(access);
    Ok(())
}
fn sign_out_core(
    client: &Client,
    endpoints: &Endpoints,
    store: &dyn TokenStore,
    prefs_path: &Path,
) -> Result<(), String> {
    if let Some(token) = store.get() {
        let _ = client
            .post(&endpoints.revoke)
            .form(&[("token", token)])
            .send();
    }
    let _ = store.delete();
    *ACCESS_TOKEN
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap() = None;
    let mut p = read_prefs_path(prefs_path);
    p.email = None;
    write_prefs_path(prefs_path, &p)
}

fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() < 256
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
fn valid_name(s: &str) -> bool {
    s.starts_with("fotocopy-")
        && s.ends_with(".db.gz")
        && s.len() < 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}
fn list_remote(
    client: &Client,
    endpoints: &Endpoints,
    token: &str,
) -> Result<Vec<CloudBackup>, String> {
    let data: DriveList = client
        .get(&endpoints.drive)
        .bearer_auth(token)
        .query(&[
            ("spaces", "appDataFolder"),
            ("q", "'appDataFolder' in parents and trashed = false"),
            ("fields", "files(id,name,size,createdTime)"),
            ("orderBy", "createdTime desc"),
        ])
        .send()
        .map_err(|_| "Gagal membaca daftar Drive".to_string())?
        .error_for_status()
        .map_err(|_| "Gagal membaca daftar Drive".to_string())?
        .json()
        .map_err(|_| "Respons Drive tidak valid".to_string())?;
    let mut files = data
        .files
        .into_iter()
        .filter(|f| valid_id(&f.id) && valid_name(&f.name))
        .map(|f| CloudBackup {
            id: f.id,
            name: f.name,
            size_bytes: f.size.and_then(|s| s.parse().ok()).unwrap_or(0),
            created_at: f.created_time.unwrap_or_default(),
        })
        .collect::<Vec<_>>();
    files.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(files)
}
fn gzip_file(src: &Path, dst: &Path) -> Result<(), String> {
    let mut input = fs::File::open(src).map_err(|e| e.to_string())?;
    let mut encoder = GzEncoder::new(
        fs::File::create(dst).map_err(|e| e.to_string())?,
        Compression::default(),
    );
    std::io::copy(&mut input, &mut encoder).map_err(|e| e.to_string())?;
    encoder.finish().map_err(|e| e.to_string())?;
    Ok(())
}
fn upload(
    client: &Client,
    endpoints: &Endpoints,
    token: &str,
    name: &str,
    path: &Path,
) -> Result<String, String> {
    let metadata = serde_json::json!({"name":name,"parents":["appDataFolder"]});
    let form = reqwest::blocking::multipart::Form::new()
        .text("metadata", metadata.to_string())
        .part(
            "file",
            reqwest::blocking::multipart::Part::bytes(fs::read(path).map_err(|e| e.to_string())?)
                .mime_str("application/gzip")
                .map_err(|e| e.to_string())?,
        );
    let response = client
        .post(&endpoints.upload)
        .bearer_auth(token)
        .multipart(form)
        .send()
        .map_err(|_| "Unggah backup ke Drive gagal".to_string())?
        .error_for_status()
        .map_err(|_| "Unggah backup ke Drive ditolak".to_string())?;
    let uploaded: DriveFile = response
        .json()
        .map_err(|_| "Respons unggah Drive tidak valid".to_string())?;
    if !valid_id(&uploaded.id) {
        return Err("ID hasil unggah Drive tidak valid".into());
    }
    Ok(uploaded.id)
}
struct TempFiles(Vec<PathBuf>);
impl Drop for TempFiles {
    fn drop(&mut self) {
        for p in &self.0 {
            let _ = fs::remove_file(p);
            for suffix in ["-wal", "-shm"] {
                let mut sidecar = p.as_os_str().to_os_string();
                sidecar.push(suffix);
                let _ = fs::remove_file(PathBuf::from(sidecar));
            }
        }
    }
}
fn cloud_backup_core(
    conn: &rusqlite::Connection,
    dir: &Path,
    client: &Client,
    endpoints: &Endpoints,
    token: &str,
    prefs_path: &Path,
    now: String,
) -> Result<CloudBackup, String> {
    let _guard = backup::lock_backup()?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let nonce = Uuid::new_v4().to_string();
    let dbpath = dir.join(format!("cloud-{nonce}.db"));
    let gzpath = dir.join(format!("cloud-{nonce}.db.gz"));
    let _cleanup = TempFiles(vec![dbpath.clone(), gzpath.clone()]);
    backup::copy_db(conn, &dbpath)?;
    gzip_file(&dbpath, &gzpath)?;
    let name = format!("fotocopy-{}.db.gz", Local::now().format("%Y%m%d-%H%M%S"));
    let id = upload(client, endpoints, token, &name, &gzpath)?;
    let size = fs::metadata(&gzpath).map_err(|e| e.to_string())?.len();
    let mut prefs = read_prefs_path(prefs_path);
    prefs.last_cloud_backup_at = Some(now.clone());
    prefs.last_cloud_error = None;
    write_prefs_path(prefs_path, &prefs)?;
    if let Ok(files) = list_remote(client, endpoints, token) {
        for old in files.iter().skip(14) {
            let _ = client
                .delete(format!(
                    "{}/{}",
                    endpoints.drive.trim_end_matches('/'),
                    old.id
                ))
                .bearer_auth(token)
                .send();
        }
    }
    Ok(CloudBackup {
        id,
        name,
        size_bytes: size,
        created_at: now,
    })
}
struct RestorePaths<'a> {
    dir: &'a Path,
    target: &'a Path,
    backup_dir: &'a Path,
}
struct DriveSession<'a> {
    client: &'a Client,
    endpoints: &'a Endpoints,
    token: &'a str,
}
fn cloud_restore_core(
    id: &str,
    paths: RestorePaths<'_>,
    state: &AppDb,
    drive: DriveSession<'_>,
) -> Result<backup::BackupInfo, String> {
    if !valid_id(id) {
        return Err("ID Drive tidak valid".into());
    }
    let _restore_lock = backup::lock_backup()?;
    let files = list_remote(drive.client, drive.endpoints, drive.token)?;
    let item = files
        .iter()
        .find(|f| f.id == id)
        .ok_or("Backup Drive tidak ditemukan")?;
    if !valid_name(&item.name) {
        return Err("Nama backup Drive tidak valid".into());
    }
    let response = drive
        .client
        .get(format!(
            "{}/{}?alt=media",
            drive.endpoints.drive.trim_end_matches('/'),
            id
        ))
        .bearer_auth(drive.token)
        .send()
        .map_err(|_| "Unduhan Drive gagal".to_string())?
        .error_for_status()
        .map_err(|_| "Unduhan Drive ditolak".to_string())?;
    let bytes = download_limited(response, MAX_DOWNLOAD)?;
    fs::create_dir_all(paths.dir).map_err(|e| e.to_string())?;
    let nonce = Uuid::new_v4();
    let gz = paths.dir.join(format!("restore-{nonce}.db.gz"));
    let dbp = paths.dir.join(format!("restore-{nonce}.db"));
    let _cleanup = TempFiles(vec![gz.clone(), dbp.clone()]);
    fs::write(&gz, &bytes).map_err(|e| e.to_string())?;
    decode_gzip(&bytes, &dbp)?;
    backup::install_import_at_locked(state, &dbp, paths.target, paths.backup_dir)
}
fn download_limited(response: Response, max_bytes: u64) -> Result<Vec<u8>, String> {
    if response.content_length().is_some_and(|n| n > max_bytes) {
        return Err("Backup Drive terlalu besar".into());
    }
    let mut limited = response.take(max_bytes + 1);
    let mut data = Vec::new();
    limited
        .read_to_end(&mut data)
        .map_err(|_| "Unduhan Drive gagal".to_string())?;
    if data.len() as u64 > max_bytes {
        return Err("Backup Drive terlalu besar".into());
    }
    Ok(data)
}
fn decode_gzip(bytes: &[u8], out: &Path) -> Result<(), String> {
    decode_gzip_limited(bytes, out, MAX_EXPANDED)
}
fn decode_gzip_limited(bytes: &[u8], out: &Path, max_bytes: u64) -> Result<(), String> {
    let decoder = GzDecoder::new(bytes);
    let mut limited = decoder.take(max_bytes + 1);
    let mut f = fs::File::create(out).map_err(|e| e.to_string())?;
    std::io::copy(&mut limited, &mut f).map_err(|_| "Isi backup gzip tidak valid".to_string())?;
    if fs::metadata(out).map_err(|e| e.to_string())?.len() > max_bytes {
        return Err("Backup hasil dekompresi terlalu besar".into());
    }
    backup::validate_backup(out)
}
fn is_due(last: Option<&str>, now: chrono::DateTime<Utc>) -> bool {
    last.and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok())
        .map(|v| now.signed_duration_since(v.to_utc()).num_seconds() > 24 * 60 * 60)
        .unwrap_or(true)
}

// Every command's filesystem, keyring, callback, and reqwest::blocking work is off Tokio's workers.
#[tauri::command]
pub async fn google_status(app: AppHandle) -> Result<GoogleStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let prefs = read_prefs(&app);
        Ok(status_core(
            oauth_config(&app).is_some(),
            prefs,
            &KeyringStore,
        ))
    })
    .await
    .map_err(|_| "Pemeriksaan status Google gagal".to_string())?
}
#[tauri::command]
pub async fn google_sign_in(app: AppHandle) -> Result<GoogleStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = SIGNIN_LOCK
            .get_or_init(|| Mutex::new(()))
            .try_lock()
            .map_err(|_| "Proses masuk sedang berjalan".to_string())?;
        let (id, secret) =
            oauth_config(&app).ok_or("Fitur Google belum dikonfigurasi oleh pengembang")?;
        let dir = data_dir(&app)?;
        let client = make_client(Duration::from_secs(30))?;
        let endpoints = Endpoints::default();
        let result = sign_in_flow(
            OAuthFlow {
                client: &client,
                endpoints: &endpoints,
                client_id: &id,
                secret: &secret,
            },
            &KeyringStore,
            &dir.join("cloud.json"),
            Duration::from_secs(180),
            |url| open::that(url).map_err(|_| "Browser tidak dapat dibuka".to_string()),
        );
        result?;
        let prefs = read_prefs(&app);
        Ok(status_core(true, prefs, &KeyringStore))
    })
    .await
    .map_err(|_| "Proses masuk gagal".to_string())?
}
#[tauri::command]
pub async fn google_sign_out(app: AppHandle) -> Result<GoogleStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = data_dir(&app)?;
        sign_out_core(
            &make_client(Duration::from_secs(8))?,
            &Endpoints::default(),
            &KeyringStore,
            &dir.join("cloud.json"),
        )?;
        Ok(status_core(
            oauth_config(&app).is_some(),
            read_prefs(&app),
            &KeyringStore,
        ))
    })
    .await
    .map_err(|_| "Proses keluar gagal".to_string())?
}
#[tauri::command]
pub async fn google_set_auto_backup(enabled: bool, app: AppHandle) -> Result<GoogleStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut p = read_prefs(&app);
        p.auto_backup = enabled;
        write_prefs(&app, &p)?;
        Ok(status_core(oauth_config(&app).is_some(), p, &KeyringStore))
    })
    .await
    .map_err(|_| "Pengaturan backup gagal".to_string())?
}
fn get_access(client: &Client, ep: &Endpoints, app: &AppHandle) -> Result<String, String> {
    let (id, secret) = oauth_config(app).ok_or("Google belum dikonfigurasi")?;
    refresh_access(client, ep, &id, &secret, &KeyringStore)
}
#[tauri::command]
pub async fn cloud_backup_now(app: AppHandle) -> Result<CloudBackup, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let client = make_client(Duration::from_secs(60))?;
        let ep = Endpoints::default();
        let token = get_access(&client, &ep, &app)?;
        let state = app.state::<AppDb>();
        let conn = db::conn(&state)?;
        let dir = data_dir(&app)?;
        cloud_backup_core(
            &conn,
            &dir,
            &client,
            &ep,
            &token,
            &dir.join("cloud.json"),
            Utc::now().to_rfc3339(),
        )
    })
    .await
    .map_err(|_| "Cadangan cloud gagal".to_string())?
}
#[tauri::command]
pub async fn cloud_backup_list(app: AppHandle) -> Result<Vec<CloudBackup>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let c = make_client(Duration::from_secs(30))?;
        let ep = Endpoints::default();
        let t = get_access(&c, &ep, &app)?;
        list_remote(&c, &ep, &t)
    })
    .await
    .map_err(|_| "Daftar backup gagal".to_string())?
}
#[tauri::command]
pub async fn cloud_backup_delete(id: String, app: AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if !valid_id(&id) {
            return Err("ID Drive tidak valid".into());
        }
        let c = make_client(Duration::from_secs(30))?;
        let ep = Endpoints::default();
        let t = get_access(&c, &ep, &app)?;
        c.delete(format!("{}/{}", ep.drive.trim_end_matches('/'), id))
            .bearer_auth(t)
            .send()
            .map_err(|_| "Gagal menghapus backup".to_string())?
            .error_for_status()
            .map_err(|_| "Gagal menghapus backup".to_string())?;
        Ok(())
    })
    .await
    .map_err(|_| "Penghapusan backup gagal".to_string())?
}
#[tauri::command]
pub async fn cloud_backup_restore(
    id: String,
    app: AppHandle,
) -> Result<backup::BackupInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if !valid_id(&id) {
            return Err("ID Drive tidak valid".into());
        }
        let c = make_client(Duration::from_secs(60))?;
        let ep = Endpoints::default();
        let t = get_access(&c, &ep, &app)?;
        let dir = data_dir(&app)?;
        let state = app.state::<AppDb>();
        cloud_restore_core(
            &id,
            RestorePaths {
                dir: &dir,
                target: &dir.join("fotocopy.db"),
                backup_dir: &dir.join("backups"),
            },
            &state,
            DriveSession {
                client: &c,
                endpoints: &ep,
                token: &t,
            },
        )
    })
    .await
    .map_err(|_| "Pemulihan backup gagal".to_string())?
}

pub fn start_auto_backup_scheduler(app: AppHandle) {
    std::thread::spawn(move || {
        let mut initial = true;
        loop {
            if !initial {
                std::thread::sleep(Duration::from_secs(3 * 60 * 60));
            }
            initial = false;
            let p = read_prefs(&app);
            if !p.auto_backup || KeyringStore.get().is_none() {
                continue;
            }
            if is_due(p.last_cloud_backup_at.as_deref(), Utc::now()) {
                let app = app.clone();
                drop(tauri::async_runtime::spawn_blocking(move || {
                    let result = (|| {
                        let client = make_client(Duration::from_secs(60))?;
                        let ep = Endpoints::default();
                        let token = get_access(&client, &ep, &app)?;
                        let state = app.state::<AppDb>();
                        let conn = db::conn(&state)?;
                        let dir = data_dir(&app)?;
                        cloud_backup_core(
                            &conn,
                            &dir,
                            &client,
                            &ep,
                            &token,
                            &dir.join("cloud.json"),
                            Utc::now().to_rfc3339(),
                        )
                    })();
                    if let Err(e) = result {
                        let mut p = read_prefs(&app);
                        p.last_cloud_error = Some(e);
                        let _ = write_prefs(&app, &p);
                    }
                }));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        sync::Arc,
        thread,
    };
    static BACKUP_TEST_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    fn fake_server(responses: Vec<(u16, String)>) -> (String, thread::JoinHandle<usize>) {
        fake_server_raw(
            responses
                .into_iter()
                .map(|(status, body)| (status, body.into_bytes()))
                .collect(),
        )
    }
    fn fake_server_raw(responses: Vec<(u16, Vec<u8>)>) -> (String, thread::JoinHandle<usize>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = format!("http://{}", listener.local_addr().unwrap());
        let handle = thread::spawn(move || {
            let mut count = 0;
            for (status, body) in responses {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(1)))
                    .unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let mut length = 0usize;
                loop {
                    line.clear();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = v.trim().parse().unwrap_or(0)
                    }
                }
                let mut bodybuf = vec![0; length];
                let _ = reader.read_exact(&mut bodybuf);
                let header = format!(
                    "HTTP/1.1 {status} Test\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&body);
                count += 1;
            }
            count
        });
        (addr, handle)
    }
    fn endpoints(base: &str) -> Endpoints {
        Endpoints {
            auth: format!("{base}/auth"),
            token: format!("{base}/token"),
            revoke: format!("{base}/revoke"),
            userinfo: format!("{base}/userinfo"),
            drive: format!("{base}/drive/files"),
            upload: format!("{base}/upload"),
        }
    }
    fn request_callback(addr: std::net::SocketAddr, path: &str) -> String {
        let mut s = TcpStream::connect(addr).unwrap();
        write!(s, "GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    }
    #[test]
    fn rfc7636_vector() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        )
    }
    #[test]
    fn auth_url_fields() {
        let u = url::Url::parse(&auth_url(
            "https://auth.test/authorize",
            "cid",
            "http://127.0.0.1:1234/",
            "st",
            "v",
        ))
        .unwrap();
        let p = u
            .query_pairs()
            .into_owned()
            .collect::<std::collections::HashMap<_, _>>();
        assert_eq!(p["state"], "st");
        assert_eq!(p["scope"], SCOPE);
        assert_eq!(p["redirect_uri"], "http://127.0.0.1:1234/");
        assert_eq!(p["code_challenge_method"], "S256")
    }
    #[test]
    fn token_exchange_success_and_error_fake_http() {
        let (base, h) = fake_server(vec![
            (200, r#"{"access_token":"a","refresh_token":"r"}"#.into()),
            (400, r#"{"error":"invalid_grant"}"#.into()),
        ]);
        let c = make_client(Duration::from_secs(2)).unwrap();
        let ep = endpoints(&base);
        let ok = token_exchange(&c, &ep, "cid", "sec", "code", "ver", "http://localhost/").unwrap();
        assert_eq!(ok.access_token.as_deref(), Some("a"));
        assert!(token_exchange(&c, &ep, "cid", "sec", "code", "ver", "http://localhost/").is_err());
        assert_eq!(h.join().unwrap(), 2)
    }
    #[test]
    fn refresh_success_and_invalid_grant_clears_store_and_memory() {
        let (base, h) = fake_server(vec![
            (200, r#"{"access_token":"fresh"}"#.into()),
            (400, r#"{"error":"invalid_grant"}"#.into()),
        ]);
        let c = make_client(Duration::from_secs(2)).unwrap();
        let ep = endpoints(&base);
        let store = MemoryTokenStore::default();
        store.set("refresh").unwrap();
        assert_eq!(
            refresh_access(&c, &ep, "cid", "sec", &store).unwrap(),
            "fresh"
        );
        store.set("refresh").unwrap();
        assert!(
            refresh_access(&c, &ep, "cid", "sec", &store)
                .unwrap_err()
                .contains("Masuk kembali")
        );
        assert!(store.get().is_none());
        assert!(ACCESS_TOKEN.get().unwrap().lock().unwrap().is_none());
        h.join().unwrap();
    }
    #[test]
    fn callback_ignores_stray_and_bad_state_then_accepts_once_and_drops() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let th = thread::spawn(move || callback(&l, "ok", Duration::from_secs(2)));
        request_callback(addr, "/favicon.ico");
        request_callback(addr, "/?state=no&code=no");
        let page = request_callback(addr, "/?state=ok&code=good");
        assert!(page.contains("Berhasil masuk, silakan kembali ke aplikasi"));
        assert!(
            page.to_ascii_lowercase()
                .contains("cache-control: no-store")
        );
        assert_eq!(th.join().unwrap().unwrap(), "good");
        assert!(TcpStream::connect(addr).is_err());
    }
    #[test]
    fn callback_access_denied_and_timeout() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = l.local_addr().unwrap();
        let th = thread::spawn(move || callback(&l, "s", Duration::from_secs(1)));
        let page = request_callback(addr, "/?state=s&error=access_denied");
        assert!(page.contains("Masuk dibatalkan"));
        assert!(!page.contains("code"));
        assert_eq!(th.join().unwrap().unwrap_err(), "Masuk dibatalkan");
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        assert_eq!(
            callback(&l, "s", Duration::from_millis(20)).unwrap_err(),
            "Waktu masuk habis"
        )
    }
    #[test]
    fn sign_in_flow_success_no_refresh_and_userinfo_failure() {
        for (responses, expect_success, expect_saved) in [
            (
                vec![
                    (200, r#"{"access_token":"a","refresh_token":"r"}"#.into()),
                    (200, r#"{"email":"x@example.test"}"#.into()),
                ],
                true,
                true,
            ),
            (
                vec![
                    (200, r#"{"access_token":"a"}"#.into()),
                    (200, r#"{"email":"x@example.test"}"#.into()),
                ],
                false,
                false,
            ),
            (
                vec![
                    (200, r#"{"access_token":"a","refresh_token":"r"}"#.into()),
                    (500, r#"{}"#.into()),
                ],
                false,
                false,
            ),
        ] {
            let (base, h) = fake_server(responses);
            let ep = endpoints(&base);
            let c = make_client(Duration::from_secs(2)).unwrap();
            let dir = tempfile::tempdir().unwrap();
            let prefs = dir.path().join("cloud.json");
            let store = MemoryTokenStore::default();
            let callback_thread = Arc::new(Mutex::new(None));
            let callback_thread_for_open = callback_thread.clone();
            let result = sign_in_flow(
                OAuthFlow {
                    client: &c,
                    endpoints: &ep,
                    client_id: "cid",
                    secret: "secret",
                },
                &store,
                &prefs,
                Duration::from_secs(2),
                |url| {
                    let u = url::Url::parse(url).unwrap();
                    let q = u
                        .query_pairs()
                        .into_owned()
                        .collect::<std::collections::HashMap<_, _>>();
                    let redirect = url::Url::parse(&q["redirect_uri"]).unwrap();
                    let addr = format!(
                        "{}:{}",
                        redirect.host_str().unwrap(),
                        redirect.port().unwrap()
                    )
                    .parse()
                    .unwrap();
                    let state = q["state"].clone();
                    let th = thread::spawn(move || {
                        request_callback(addr, &format!("/?state={state}&code=test"))
                    });
                    *callback_thread_for_open.lock().unwrap() = Some(th);
                    Ok(())
                },
            );
            callback_thread
                .lock()
                .unwrap()
                .take()
                .unwrap()
                .join()
                .unwrap();
            assert_eq!(result.is_ok(), expect_success);
            assert_eq!(store.get().is_some(), expect_saved);
            if !expect_saved {
                assert!(read_prefs_path(&prefs).email.is_none())
            }
            h.join().unwrap();
        }
    }
    #[test]
    fn sign_out_clears_even_when_revoke_offline() {
        let (base, h) = fake_server(vec![(500, "offline".into())]);
        let ep = endpoints(&base);
        let c = make_client(Duration::from_secs(2)).unwrap();
        let store = MemoryTokenStore::default();
        store.set("r").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let prefs = dir.path().join("cloud.json");
        write_prefs_path(
            &prefs,
            &CloudPrefs {
                email: Some("a".into()),
                ..Default::default()
            },
        )
        .unwrap();
        sign_out_core(&c, &ep, &store, &prefs).unwrap();
        assert!(store.get().is_none());
        assert!(read_prefs_path(&prefs).email.is_none());
        h.join().unwrap();
    }
    #[tokio::test]
    async fn blocking_http_core_is_safe_inside_tokio_runtime() {
        let (base, h) = fake_server(vec![(200, r#"{"access_token":"a"}"#.into())]);
        let ep = endpoints(&base);
        let result = tauri::async_runtime::spawn_blocking(move || {
            token_exchange(
                &make_client(Duration::from_secs(2)).unwrap(),
                &ep,
                "cid",
                "sec",
                "code",
                "ver",
                "http://localhost/",
            )
        })
        .await
        .unwrap();
        assert!(result.is_ok());
        h.join().unwrap();
    }
    #[test]
    fn drive_lists_ignore_invalid_and_rotation_failures_are_best_effort() {
        let files=(0..16).map(|i|format!(r#"{{"id":"id{i}","name":"fotocopy-20260101-{i:06}.db.gz","size":"4","createdTime":"2026-01-{day:02}T00:00:00Z"}}"#,day=i+1)).chain([r#"{"id":"../bad","name":"fotocopy-20260101-010101.db.gz"}"#.into(),r#"{"id":"ok","name":"../../x.db.gz"}"#.into()]).collect::<Vec<_>>().join(",");
        let (base, h) = fake_server(vec![(200, format!(r#"{{"files":[{files}]}}"#))]);
        let ep = endpoints(&base);
        let list = list_remote(&make_client(Duration::from_secs(2)).unwrap(), &ep, "t").unwrap();
        assert_eq!(list.len(), 16);
        assert!(list[0].created_at > list[1].created_at);
        h.join().unwrap();
    }
    fn fixture_connection() -> rusqlite::Connection {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        db::initialize(&conn).unwrap();
        conn
    }
    fn remote_files(count: usize) -> String {
        (0..count)
            .map(|i| format!(r#"{{"id":"id{i}","name":"fotocopy-20260101-{i:06}.db.gz","size":"4","createdTime":"2026-01-{day:02}T00:00:00Z"}}"#, day=i+1))
            .collect::<Vec<_>>()
            .join(",")
    }
    #[test]
    fn cloud_upload_rotates_sixteen_to_fourteen_and_sets_prefs() {
        let _serial = BACKUP_TEST_LOCK
            .get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let (base, server) = fake_server(vec![
            (
                200,
                r#"{"id":"new_id","name":"fotocopy-test.db.gz"}"#.into(),
            ),
            (200, format!(r#"{{"files":[{}]}}"#, remote_files(16))),
            (500, "offline".into()),
            (500, "offline".into()),
        ]);
        let dir = tempfile::tempdir().unwrap();
        let conn = fixture_connection();
        let stamp = "2026-02-01T00:00:00Z".to_string();
        let backup = cloud_backup_core(
            &conn,
            dir.path(),
            &make_client(Duration::from_secs(2)).unwrap(),
            &endpoints(&base),
            "access",
            &dir.path().join("cloud.json"),
            stamp.clone(),
        )
        .unwrap();
        assert_eq!(backup.id, "new_id");
        assert_eq!(backup.created_at, stamp);
        assert_eq!(
            read_prefs_path(&dir.path().join("cloud.json"))
                .last_cloud_backup_at
                .as_deref(),
            Some(stamp.as_str())
        );
        assert_eq!(server.join().unwrap(), 4, "upload, list, and two deletes");
        assert_eq!(
            fs::read_dir(dir.path()).unwrap().count(),
            1,
            "temporary database and gzip files were cleaned"
        );
    }
    #[test]
    fn cloud_rotation_list_failure_does_not_fail_uploaded_backup() {
        let _serial = BACKUP_TEST_LOCK
            .get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let (base, server) = fake_server(vec![
            (
                200,
                r#"{"id":"new_id","name":"fotocopy-test.db.gz"}"#.into(),
            ),
            (500, "offline".into()),
        ]);
        let dir = tempfile::tempdir().unwrap();
        let conn = fixture_connection();
        let backup = cloud_backup_core(
            &conn,
            dir.path(),
            &make_client(Duration::from_secs(2)).unwrap(),
            &endpoints(&base),
            "access",
            &dir.path().join("cloud.json"),
            "now".into(),
        )
        .unwrap();
        assert_eq!(backup.id, "new_id");
        assert_eq!(
            read_prefs_path(&dir.path().join("cloud.json"))
                .last_cloud_backup_at
                .as_deref(),
            Some("now")
        );
        assert_eq!(server.join().unwrap(), 2);
    }
    #[test]
    fn cloud_upload_failure_cleans_temporary_database_files() {
        let _serial = BACKUP_TEST_LOCK
            .get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let (base, server) = fake_server(vec![(500, "upload failed".into())]);
        let dir = tempfile::tempdir().unwrap();
        let conn = fixture_connection();
        assert!(
            cloud_backup_core(
                &conn,
                dir.path(),
                &make_client(Duration::from_secs(2)).unwrap(),
                &endpoints(&base),
                "access",
                &dir.path().join("cloud.json"),
                "now".into()
            )
            .is_err()
        );
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
        assert_eq!(server.join().unwrap(), 1);
    }
    #[test]
    fn cloud_json_actual_io_corrupt_defaults_and_is_due_edges() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("cloud.json");
        let mut prefs = CloudPrefs {
            auto_backup: true,
            last_cloud_backup_at: Some("2026-01-01T00:00:00Z".into()),
            ..Default::default()
        };
        write_prefs_path(&p, &prefs).unwrap();
        assert!(read_prefs_path(&p).auto_backup);
        fs::write(&p, "{").unwrap();
        assert!(!read_prefs_path(&p).auto_backup);
        let now = chrono::DateTime::parse_from_rfc3339("2026-01-02T00:00:00Z")
            .unwrap()
            .to_utc();
        assert!(is_due(None, now));
        assert!(!is_due(Some("2026-01-01T01:00:00Z"), now));
        assert!(is_due(Some("2025-12-31T23:00:00Z"), now));
        assert!(is_due(Some("broken"), now));
        prefs.auto_backup = false;
    }
    #[test]
    fn missing_client_id_reports_unconfigured() {
        let store = MemoryTokenStore::default();
        let status = status_core(false, CloudPrefs::default(), &store);
        assert!(!status.configured);
        assert!(!status.signed_in);
    }
    #[test]
    fn gzip_real_sqlite_restore_source_validates() {
        let d = tempfile::tempdir().unwrap();
        let dbp = d.path().join("source.db");
        let gz = d.path().join("source.db.gz");
        let c = rusqlite::Connection::open(&dbp).unwrap();
        db::initialize(&c).unwrap();
        drop(c);
        gzip_file(&dbp, &gz).unwrap();
        let bytes = fs::read(gz).unwrap();
        let restored = d.path().join("restored.db");
        decode_gzip(&bytes, &restored).unwrap();
        backup::validate_backup(&restored).unwrap();
    }
    #[test]
    fn gzip_decompression_limit_rejects_expansion_bomb() {
        let dir = tempfile::tempdir().unwrap();
        let expanded = vec![0u8; 64 * 1024];
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&expanded).unwrap();
        let compressed = encoder.finish().unwrap();
        assert!(compressed.len() < 1024);
        assert!(
            decode_gzip_limited(&compressed, &dir.path().join("expanded.db"), 1024)
                .unwrap_err()
                .contains("terlalu besar")
        );
    }
    #[test]
    fn restore_imports_gzipped_database_and_restores_data() {
        let _serial = BACKUP_TEST_LOCK
            .get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let source_path = dir.path().join("source.db");
        let source = rusqlite::Connection::open(&source_path).unwrap();
        db::initialize(&source).unwrap();
        crate::settings::settings_save_db(
            &source,
            crate::settings::Settings {
                store_name: "Cloud source".into(),
                store_address: "Jalan".into(),
                store_phone: "123".into(),
            },
        )
        .unwrap();
        drop(source);
        let gzip_path = dir.path().join("download.db.gz");
        gzip_file(&source_path, &gzip_path).unwrap();
        let expanded = dir.path().join("expanded.db");
        decode_gzip(&fs::read(gzip_path).unwrap(), &expanded).unwrap();
        let target = dir.path().join("fotocopy.db");
        let active = rusqlite::Connection::open(&target).unwrap();
        db::initialize(&active).unwrap();
        crate::settings::settings_save_db(
            &active,
            crate::settings::Settings {
                store_name: "Old data".into(),
                store_address: "Old".into(),
                store_phone: "0".into(),
            },
        )
        .unwrap();
        let state = AppDb(Mutex::new(active));
        backup::install_import_at(&state, &expanded, &target, &dir.path().join("backups")).unwrap();
        assert_eq!(
            crate::settings::settings_get_db(&db::conn(&state).unwrap())
                .unwrap()
                .store_name,
            "Cloud source"
        );
    }
    #[test]
    fn fake_drive_restore_downloads_and_installs_database() {
        let _serial = BACKUP_TEST_LOCK
            .get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let dir = tempfile::tempdir().unwrap();
        let source_db = dir.path().join("remote.db");
        let source = rusqlite::Connection::open(&source_db).unwrap();
        db::initialize(&source).unwrap();
        crate::settings::settings_save_db(
            &source,
            crate::settings::Settings {
                store_name: "Remote snapshot".into(),
                store_address: "Remote road".into(),
                store_phone: "555".into(),
            },
        )
        .unwrap();
        drop(source);
        let compressed_path = dir.path().join("remote.gz");
        gzip_file(&source_db, &compressed_path).unwrap();
        let compressed = fs::read(compressed_path).unwrap();
        let listing=br#"{"files":[{"id":"drive_id","name":"fotocopy-20260101-010101.db.gz","size":"99","createdTime":"2026-01-01T00:00:00Z"}]}"#.to_vec();
        let (base, server) = fake_server_raw(vec![(200, listing), (200, compressed)]);
        let target = dir.path().join("local.db");
        let active = rusqlite::Connection::open(&target).unwrap();
        db::initialize(&active).unwrap();
        crate::settings::settings_save_db(
            &active,
            crate::settings::Settings {
                store_name: "Old local".into(),
                store_address: "Old".into(),
                store_phone: "000".into(),
            },
        )
        .unwrap();
        let state = AppDb(Mutex::new(active));
        let info = cloud_restore_core(
            "drive_id",
            RestorePaths {
                dir: dir.path(),
                target: &target,
                backup_dir: &dir.path().join("backups"),
            },
            &state,
            DriveSession {
                client: &make_client(Duration::from_secs(2)).unwrap(),
                endpoints: &endpoints(&base),
                token: "access",
            },
        )
        .unwrap();
        assert!(info.size_bytes > 0);
        assert_eq!(
            crate::settings::settings_get_db(&db::conn(&state).unwrap())
                .unwrap()
                .store_name,
            "Remote snapshot"
        );
        assert_eq!(server.join().unwrap(), 2);
        let leftovers = fs::read_dir(dir.path())
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with("restore-"))
            .collect::<Vec<_>>();
        assert!(
            leftovers.is_empty(),
            "restore temp files remain: {leftovers:?}"
        );
    }
    #[test]
    fn download_limit_checks_content_length_before_reading_body() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let th = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            loop {
                line.clear();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
            }
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                MAX_DOWNLOAD + 1
            )
            .unwrap();
        });
        let response = make_client(Duration::from_secs(2))
            .unwrap()
            .get(format!("http://{addr}/large"))
            .send()
            .unwrap();
        assert!(
            download_limited(response, MAX_DOWNLOAD)
                .unwrap_err()
                .contains("terlalu besar")
        );
        th.join().unwrap();
    }
    #[test]
    fn download_limit_stops_chunked_stream_without_content_length() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let th = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            loop {
                line.clear();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
            }
            stream.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n5\r\n12345\r\n0\r\n\r\n").unwrap();
        });
        let response = make_client(Duration::from_secs(2))
            .unwrap()
            .get(format!("http://{addr}/large"))
            .send()
            .unwrap();
        assert!(response.content_length().is_none());
        assert!(
            download_limited(response, 4)
                .unwrap_err()
                .contains("terlalu besar")
        );
        th.join().unwrap();
    }
    #[test]
    fn id_name_and_download_bounds() {
        assert!(valid_id("abc_123-"));
        assert!(!valid_id("../abc"));
        assert!(valid_name("fotocopy-20260101-010101.db.gz"));
        assert!(!valid_name("../evil.db.gz"));
    }
}
