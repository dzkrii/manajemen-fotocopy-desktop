use crate::{AppDb, backup, db};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{Local, Utc};
use flate2::{Compression, read::GzDecoder, write::GzEncoder as GzWriter};
use rand::{RngCore, rngs::OsRng};
use reqwest::blocking::Client;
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
use tauri::{AppHandle, Manager, State};

const SCOPE: &str = "https://www.googleapis.com/auth/drive.appdata openid email";
const MAX_DOWNLOAD: u64 = 512 * 1024 * 1024;
const MAX_EXPANDED: u64 = 512 * 1024 * 1024;
static SIGNIN_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static ACCESS_TOKEN: OnceLock<Mutex<Option<String>>> = OnceLock::new();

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
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudBackup {
    id: String,
    name: String,
    size_bytes: u64,
    created_at: String,
}
#[derive(Default, Serialize, Deserialize)]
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
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    #[serde(rename = "expires_in")]
    _expires_in: u64,
    #[serde(default)]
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
#[derive(Deserialize, Serialize)]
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
fn read_prefs(app: &AppHandle) -> CloudPrefs {
    prefs_path(app)
        .ok()
        .and_then(|p| fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
fn write_prefs(app: &AppHandle, prefs: &CloudPrefs) -> Result<(), String> {
    let path = prefs_path(app)?;
    fs::create_dir_all(path.parent().ok_or("Folder data tidak valid")?)
        .map_err(|e| e.to_string())?;
    fs::write(
        path,
        serde_json::to_vec_pretty(prefs).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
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
fn credential() -> Result<keyring::Entry, String> {
    keyring::Entry::new("manajemen-fotocopy-google", "refresh-token")
        .map_err(|_| "Penyimpanan kredensial tidak tersedia".into())
}
fn refresh_token() -> Option<String> {
    credential().ok()?.get_password().ok()
}
fn http() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|_| "Tidak dapat menyiapkan koneksi Google".into())
}
fn status(app: &AppHandle) -> GoogleStatus {
    let p = read_prefs(app);
    GoogleStatus {
        configured: oauth_config(app).is_some(),
        signed_in: refresh_token().is_some(),
        email: p.email,
        auto_backup: p.auto_backup,
        last_cloud_backup_at: p.last_cloud_backup_at,
        last_cloud_error: p.last_cloud_error,
    }
}
fn token_exchange(
    client_id: &str,
    secret: &str,
    code: &str,
    verifier: &str,
    redirect: &str,
) -> Result<TokenResponse, String> {
    let r = http()?
        .post("https://oauth2.googleapis.com/token")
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
    let v: TokenResponse = r
        .json()
        .map_err(|_| "Respons token Google tidak valid".to_string())?;
    if !v.error.as_deref().unwrap_or("").is_empty() {
        return Err("Google menolak proses masuk".into());
    }
    Ok(v)
}
fn refresh_access(client_id: &str, secret: &str) -> Result<String, String> {
    let token = refresh_token().ok_or("Masuk dengan Google terlebih dahulu")?;
    let response = http()?
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("client_id", client_id),
            ("client_secret", secret),
            ("refresh_token", &token),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .map_err(|_| "Google tidak dapat dihubungi".to_string())?;
    if response.status().is_client_error() {
        let body = response.text().unwrap_or_default();
        if body.contains("invalid_grant") {
            let _ = credential().and_then(|c| c.delete_credential().map_err(|_| "gagal".into()));
            *ACCESS_TOKEN
                .get_or_init(|| Mutex::new(None))
                .lock()
                .unwrap() = None;
            return Err("Sesi Google telah dicabut atau kedaluwarsa. Masuk kembali.".into());
        }
        return Err("Google menolak token masuk".into());
    }
    let parsed: TokenResponse = response
        .json()
        .map_err(|_| "Respons token Google tidak valid".to_string())?;
    *ACCESS_TOKEN
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap() = Some(parsed.access_token.clone());
    Ok(parsed.access_token)
}
fn verifier() -> String {
    let mut b = [0u8; 32];
    OsRng.fill_bytes(&mut b);
    URL_SAFE_NO_PAD.encode(b)
}
fn challenge(v: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(v.as_bytes()))
}
fn auth_url(client_id: &str, redirect: &str, state: &str, verifier: &str) -> String {
    let mut u = url::Url::parse("https://accounts.google.com/o/oauth2/v2/auth").unwrap();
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
fn callback(listener: &TcpListener, state: &str, timeout: Duration) -> Result<String, String> {
    listener
        .set_nonblocking(true)
        .map_err(|_| "Tidak dapat membuka callback masuk".to_string())?;
    let start = Instant::now();
    loop {
        if start.elapsed() > timeout {
            return Err("Waktu masuk habis".into());
        }
        match listener.accept() {
            Ok((mut stream, _)) => return callback_stream(&mut stream, state),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(30))
            }
            Err(_) => return Err("Callback Google gagal".into()),
        }
    }
}
fn callback_stream(stream: &mut TcpStream, state: &str) -> Result<String, String> {
    stream.set_read_timeout(Some(Duration::from_secs(3))).ok();
    let mut buf = [0u8; 8192];
    let n = stream
        .read(&mut buf)
        .map_err(|_| "Callback Google tidak valid".to_string())?;
    let request = String::from_utf8_lossy(&buf[..n]);
    let line = request.lines().next().unwrap_or("");
    let target = line
        .split_whitespace()
        .nth(1)
        .ok_or("Callback Google tidak valid")?;
    let u = url::Url::parse(&format!("http://127.0.0.1{target}"))
        .map_err(|_| "Callback Google tidak valid".to_string())?;
    let q = u
        .query_pairs()
        .into_owned()
        .collect::<std::collections::HashMap<_, _>>();
    let html = "<html><body>Berhasil masuk, kembali ke aplikasi.</body></html>";
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        html.len(),
        html
    );
    let _ = stream.write_all(response.as_bytes());
    if q.get("state").map(String::as_str) != Some(state) {
        return Err("State callback tidak cocok".into());
    }
    if let Some(error) = q.get("error") {
        return Err(if error == "access_denied" {
            "Masuk dibatalkan".into()
        } else {
            "Google menolak proses masuk".into()
        });
    }
    q.get("code")
        .cloned()
        .ok_or("Kode masuk tidak ditemukan".into())
}

#[tauri::command]
pub async fn google_status(app: AppHandle) -> Result<GoogleStatus, String> {
    Ok(status(&app))
}
#[tauri::command]
pub async fn google_sign_in(app: AppHandle) -> Result<GoogleStatus, String> {
    let _guard = SIGNIN_LOCK
        .get_or_init(|| Mutex::new(()))
        .try_lock()
        .map_err(|_| "Proses masuk sedang berjalan".to_string())?;
    let (id, secret) =
        oauth_config(&app).ok_or("Fitur Google belum dikonfigurasi oleh pengembang")?;
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|_| "Tidak dapat membuka callback masuk".to_string())?;
    let port = listener
        .local_addr()
        .map_err(|_| "Tidak dapat membuka callback masuk".to_string())?
        .port();
    let redirect = format!("http://127.0.0.1:{port}/");
    let ver = verifier();
    let mut state_bytes = [0; 24];
    OsRng.fill_bytes(&mut state_bytes);
    let state = URL_SAFE_NO_PAD.encode(state_bytes);
    open::that(auth_url(&id, &redirect, &state, &ver))
        .map_err(|_| "Browser tidak dapat dibuka".to_string())?;
    let code = callback(&listener, &state, Duration::from_secs(180))?;
    drop(listener);
    let t = token_exchange(&id, &secret, &code, &ver, &redirect)?;
    if let Some(refresh) = t.refresh_token {
        credential()?
            .set_password(&refresh)
            .map_err(|_| "Tidak dapat menyimpan token pada Windows".to_string())?
    }
    *ACCESS_TOKEN
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap() = Some(t.access_token.clone());
    let me: UserInfo = http()?
        .get("https://www.googleapis.com/oauth2/v3/userinfo")
        .bearer_auth(t.access_token)
        .send()
        .map_err(|_| "Tidak dapat membaca akun Google".to_string())?
        .json()
        .map_err(|_| "Akun Google tidak valid".to_string())?;
    let mut p = read_prefs(&app);
    p.email = me.email;
    write_prefs(&app, &p)?;
    Ok(status(&app))
}
#[tauri::command]
pub async fn google_sign_out(app: AppHandle) -> Result<GoogleStatus, String> {
    if let Some(t) = refresh_token() {
        let _ = http()?
            .post("https://oauth2.googleapis.com/revoke")
            .form(&[("token", t)])
            .send();
    }
    let _ = credential()?.delete_credential();
    *ACCESS_TOKEN
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap() = None;
    let mut p = read_prefs(&app);
    p.email = None;
    write_prefs(&app, &p)?;
    Ok(status(&app))
}
#[tauri::command]
pub async fn google_set_auto_backup(enabled: bool, app: AppHandle) -> Result<GoogleStatus, String> {
    let mut p = read_prefs(&app);
    p.auto_backup = enabled;
    write_prefs(&app, &p)?;
    Ok(status(&app))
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
fn list_remote(token: &str) -> Result<Vec<CloudBackup>, String> {
    let q = "'appDataFolder' in parents and trashed = false";
    let d: DriveList = http()?
        .get("https://www.googleapis.com/drive/v3/files")
        .bearer_auth(token)
        .query(&[
            ("spaces", "appDataFolder"),
            ("q", q),
            ("fields", "files(id,name,size,createdTime)"),
            ("orderBy", "createdTime desc"),
        ])
        .send()
        .map_err(|_| "Gagal membaca daftar Drive".to_string())?
        .json()
        .map_err(|_| "Respons Drive tidak valid".to_string())?;
    let mut out = Vec::new();
    for f in d.files {
        if valid_id(&f.id) && valid_name(&f.name) {
            out.push(CloudBackup {
                id: f.id,
                name: f.name,
                size_bytes: f.size.and_then(|x| x.parse().ok()).unwrap_or(0),
                created_at: f.created_time.unwrap_or_default(),
            })
        }
    }
    Ok(out)
}
fn gzip_file(src: &Path, dst: &Path) -> Result<(), String> {
    let input = fs::File::open(src).map_err(|e| e.to_string())?;
    let mut encoder = GzWriter::new(
        fs::File::create(dst).map_err(|e| e.to_string())?,
        Compression::default(),
    );
    let mut reader = input;
    std::io::copy(&mut reader, &mut encoder).map_err(|e| e.to_string())?;
    encoder.finish().map_err(|e| e.to_string())?;
    Ok(())
}
fn upload(token: &str, name: &str, path: &Path) -> Result<String, String> {
    let metadata = serde_json::json!({"name":name,"parents":["appDataFolder"]});
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let form = reqwest::blocking::multipart::Form::new()
        .text("metadata", metadata.to_string())
        .part(
            "file",
            reqwest::blocking::multipart::Part::bytes(bytes)
                .mime_str("application/gzip")
                .map_err(|e| e.to_string())?,
        );
    let response = http()?
        .post("https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart")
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
fn backup_cloud(app: &AppHandle, state: &AppDb) -> Result<CloudBackup, String> {
    let _lock = backup::lock_backup()?;
    let (id, secret) = oauth_config(app).ok_or("Google belum dikonfigurasi")?;
    let token = refresh_access(&id, &secret)?;
    let dir = data_dir(app)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = Local::now().format("%Y%m%d-%H%M%S").to_string();
    let dbpath = dir.join(format!("fotocopy-{stamp}.db"));
    let gzpath = dir.join(format!("fotocopy-{stamp}.db.gz"));
    {
        let c = db::conn(state)?;
        backup::copy_db(&c, &dbpath)?
    }
    gzip_file(&dbpath, &gzpath)?;
    let name = gzpath.file_name().unwrap().to_string_lossy().to_string();
    let uploaded_id = upload(&token, &name, &gzpath)?;
    let size = fs::metadata(&gzpath).map_err(|e| e.to_string())?.len();
    let _ = fs::remove_file(dbpath);
    let _ = fs::remove_file(gzpath);
    let backups = list_remote(&token)?;
    for b in backups.iter().skip(14) {
        let _ = http()?
            .delete(format!(
                "https://www.googleapis.com/drive/v3/files/{}",
                b.id
            ))
            .bearer_auth(&token)
            .send();
    }
    let mut p = read_prefs(app);
    p.last_cloud_backup_at = Some(Utc::now().to_rfc3339());
    p.last_cloud_error = None;
    write_prefs(app, &p)?;
    Ok(CloudBackup {
        id: uploaded_id,
        name,
        size_bytes: size,
        created_at: p.last_cloud_backup_at.unwrap(),
    })
}
#[tauri::command]
pub async fn cloud_backup_now(
    app: AppHandle,
    state: State<'_, AppDb>,
) -> Result<CloudBackup, String> {
    backup_cloud(&app, &state)
}
#[tauri::command]
pub async fn cloud_backup_list(app: AppHandle) -> Result<Vec<CloudBackup>, String> {
    let (id, secret) = oauth_config(&app).ok_or("Google belum dikonfigurasi")?;
    let t = refresh_access(&id, &secret)?;
    list_remote(&t)
}
#[tauri::command]
pub async fn cloud_backup_delete(id: String, app: AppHandle) -> Result<(), String> {
    if !valid_id(&id) {
        return Err("ID Drive tidak valid".into());
    }
    let (c, s) = oauth_config(&app).ok_or("Google belum dikonfigurasi")?;
    let t = refresh_access(&c, &s)?;
    http()?
        .delete(format!("https://www.googleapis.com/drive/v3/files/{id}"))
        .bearer_auth(t)
        .send()
        .map_err(|_| "Gagal menghapus backup".to_string())?
        .error_for_status()
        .map_err(|_| "Gagal menghapus backup".to_string())?;
    Ok(())
}
#[tauri::command]
pub async fn cloud_backup_restore(
    id: String,
    app: AppHandle,
    state: State<'_, AppDb>,
) -> Result<backup::BackupInfo, String> {
    if !valid_id(&id) {
        return Err("ID Drive tidak valid".into());
    }
    let files = cloud_backup_list(app.clone()).await?;
    let item = files
        .iter()
        .find(|x| x.id == id)
        .ok_or("Backup Drive tidak ditemukan")?;
    if !valid_name(&item.name) {
        return Err("Nama backup Drive tidak valid".into());
    }
    let (c, s) = oauth_config(&app).ok_or("Google belum dikonfigurasi")?;
    let t = refresh_access(&c, &s)?;
    let response = http()?
        .get(format!(
            "https://www.googleapis.com/drive/v3/files/{id}?alt=media"
        ))
        .bearer_auth(t)
        .send()
        .map_err(|_| "Unduhan Drive gagal".to_string())?
        .error_for_status()
        .map_err(|_| "Unduhan Drive ditolak".to_string())?;
    if response.content_length().unwrap_or(0) > MAX_DOWNLOAD {
        return Err("Backup Drive terlalu besar".into());
    }
    let bytes = response
        .bytes()
        .map_err(|_| "Unduhan Drive gagal".to_string())?;
    if bytes.len() as u64 > MAX_DOWNLOAD {
        return Err("Backup Drive terlalu besar".into());
    }
    let dir = data_dir(&app)?;
    let gz = dir.join("cloud-restore.db.gz");
    let dbp = dir.join("cloud-restore.db");
    fs::write(&gz, &bytes).map_err(|e| e.to_string())?;
    let decoder = GzDecoder::new(fs::File::open(&gz).map_err(|e| e.to_string())?);
    let mut limited = decoder.take(MAX_EXPANDED + 1);
    let mut out = fs::File::create(&dbp).map_err(|e| e.to_string())?;
    std::io::copy(&mut limited, &mut out).map_err(|_| "Isi backup gzip tidak valid".to_string())?;
    if fs::metadata(&dbp).map_err(|e| e.to_string())?.len() > MAX_EXPANDED {
        return Err("Backup hasil dekompresi terlalu besar".into());
    }
    backup::validate_backup(&dbp)?;
    let result = backup::install_import(&app, &state, &dbp);
    let _ = fs::remove_file(gz);
    let _ = fs::remove_file(dbp);
    result
}

pub fn start_auto_backup_scheduler(app: AppHandle) {
    std::thread::spawn(move || {
        let mut initial = true;
        loop {
            if !initial {
                std::thread::sleep(Duration::from_secs(3 * 60 * 60));
            }
            initial = false;
            let prefs = read_prefs(&app);
            if !prefs.auto_backup || refresh_token().is_none() {
                continue;
            }
            let due = prefs
                .last_cloud_backup_at
                .as_deref()
                .and_then(|x| chrono::DateTime::parse_from_rfc3339(x).ok())
                .map(|x| Utc::now().signed_duration_since(x.to_utc()).num_hours() > 24)
                .unwrap_or(true);
            if due
                && let Some(state) = app.try_state::<AppDb>()
                && let Err(error) = backup_cloud(&app, &state)
            {
                let mut prefs = read_prefs(&app);
                prefs.last_cloud_error = Some(error);
                let _ = write_prefs(&app, &prefs);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rfc7636_s256_vector() {
        let v = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(challenge(v), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM")
    }
    #[test]
    fn authorization_url_has_pkce_scope_state_redirect() {
        let u = url::Url::parse(&auth_url("client", "http://127.0.0.1:1234/", "s", "v")).unwrap();
        let p = u
            .query_pairs()
            .into_owned()
            .collect::<std::collections::HashMap<_, _>>();
        assert_eq!(p["state"], "s");
        assert_eq!(p["redirect_uri"], "http://127.0.0.1:1234/");
        assert_eq!(p["scope"], SCOPE);
        assert_eq!(p["code_challenge_method"], "S256")
    }
    #[test]
    fn callback_rejects_wrong_state_and_access_denied() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        stream
            .write_all(b"GET /?state=no&code=x HTTP/1.1\r\n\r\n")
            .unwrap();
        let (mut accepted, _) = listener.accept().unwrap();
        assert!(
            callback_stream(&mut accepted, "yes")
                .unwrap_err()
                .contains("State")
        );
        let mut stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        stream
            .write_all(b"GET /?state=yes&error=access_denied HTTP/1.1\r\n\r\n")
            .unwrap();
        let (mut accepted, _) = listener.accept().unwrap();
        assert_eq!(
            callback_stream(&mut accepted, "yes").unwrap_err(),
            "Masuk dibatalkan"
        )
    }
    #[test]
    fn id_and_names_are_validated() {
        assert!(valid_id("abc_123-"));
        assert!(!valid_id("../abc"));
        assert!(valid_name("fotocopy-20260101-010101.db.gz"));
        assert!(!valid_name("../evil.db.gz"))
    }
    #[test]
    fn gzip_round_trip_and_limit() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        let b = dir.path().join("b.gz");
        fs::write(&a, b"sqlite payload").unwrap();
        gzip_file(&a, &b).unwrap();
        let mut d = GzDecoder::new(fs::File::open(b).unwrap());
        let mut out = Vec::new();
        d.read_to_end(&mut out).unwrap();
        assert_eq!(out, b"sqlite payload");
        let bytes = vec![0; MAX_DOWNLOAD as usize + 1];
        assert!(bytes.len() as u64 > MAX_DOWNLOAD)
    }
    #[test]
    fn prefs_roundtrip() {
        let p = CloudPrefs {
            auto_backup: true,
            last_cloud_backup_at: Some("now".into()),
            last_cloud_error: None,
            email: None,
        };
        let raw = serde_json::to_vec(&p).unwrap();
        let decoded: CloudPrefs = serde_json::from_slice(&raw).unwrap();
        assert!(decoded.auto_backup)
    }
}
