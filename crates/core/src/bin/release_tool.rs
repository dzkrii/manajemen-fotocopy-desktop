//! Utilitas CLI rilis untuk kunci Ed25519 dan pembuatan `latest.json`.
//!
//! Perintah:
//! - `release-tool keygen`
//! - `release-tool pubkey` (membaca private key base64 dari env `UPDATE_SIGNING_KEY`)
//! - `release-tool manifest --version <v> --repo <owner/repo> [--notes-file <path> | --notes <text>] [--windows <path>] [--linux <path>] --output <latest.json>`

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;

use chrono::Utc;
use fotocopy_core::updater::{
    PlatformAsset, UpdateManifest, compute_file_sha256, derive_public_key, generate_keypair,
    sign_payload,
};

fn usage() -> ! {
    eprintln!(
        "Pemakaian:\n\
         \trelease-tool keygen\n\
         \trelease-tool pubkey\n\
         \trelease-tool manifest --version <semver> --repo <owner/repo> [--windows <path>] [--linux <path>] [--notes <teks> | --notes-file <path>] --output <latest.json>"
    );
    process::exit(2);
}

fn require_signing_key() -> String {
    env::var("UPDATE_SIGNING_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            eprintln!("Galat: variabel lingkungan UPDATE_SIGNING_KEY wajib diisi.");
            process::exit(1);
        })
}

fn cmd_keygen() {
    let (pub_key, priv_key) = generate_keypair();
    println!("UPDATE_SIGNING_KEY (simpan sebagai GitHub Actions Secret, JANGAN commit ke repo):");
    println!("{priv_key}");
    println!();
    println!("FOTOCOPY_UPDATE_PUBKEY (public key Ed25519, aman ditanam di aplikasi):");
    println!("{pub_key}");
}

fn cmd_pubkey() {
    let priv_key = require_signing_key();
    match derive_public_key(&priv_key) {
        Ok(pub_key) => println!("{pub_key}"),
        Err(e) => {
            eprintln!("Galat: {e}");
            process::exit(1);
        }
    }
}

fn cmd_manifest(args: &[String]) {
    let mut version: Option<String> = None;
    let mut repo: Option<String> = None;
    let mut notes = String::new();
    let mut notes_file: Option<PathBuf> = None;
    let mut windows_path: Option<PathBuf> = None;
    let mut linux_path: Option<PathBuf> = None;
    let mut output_path: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let next = |idx: &mut usize| -> String {
            *idx += 1;
            args.get(*idx).cloned().unwrap_or_else(|| usage())
        };
        match flag {
            "--version" => version = Some(next(&mut i)),
            "--repo" => repo = Some(next(&mut i)),
            "--notes" => notes = next(&mut i),
            "--notes-file" => notes_file = Some(PathBuf::from(next(&mut i))),
            "--windows" => windows_path = Some(PathBuf::from(next(&mut i))),
            "--linux" => linux_path = Some(PathBuf::from(next(&mut i))),
            "--output" => output_path = Some(PathBuf::from(next(&mut i))),
            _ => {
                eprintln!("Argumen tidak dikenal: {flag}");
                usage();
            }
        }
        i += 1;
    }

    let version = version
        .map(|v| v.trim().trim_start_matches('v').to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| usage());
    if semver::Version::parse(&version).is_err() {
        eprintln!("Galat: versi '{version}' bukan SemVer yang valid.");
        process::exit(1);
    }
    let repo = repo.filter(|r| !r.trim().is_empty()).unwrap_or_else(|| usage());
    let output_path = output_path.unwrap_or_else(|| usage());

    if let Some(nf) = notes_file {
        notes = fs::read_to_string(&nf).unwrap_or_else(|e| {
            eprintln!("Galat membaca {}: {e}", nf.display());
            process::exit(1);
        });
    }

    let priv_key = require_signing_key();
    let tag = format!("v{version}");
    let mut platforms = BTreeMap::new();

    for (platform, maybe_path) in [
        ("windows-x86_64", windows_path),
        ("linux-x86_64", linux_path),
    ] {
        let Some(path) = maybe_path else {
            continue;
        };
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_else(|| {
                eprintln!("Nama berkas tidak valid: {}", path.display());
                process::exit(1);
            });
        let (sha256, size_bytes) = compute_file_sha256(&path).unwrap_or_else(|e| {
            eprintln!("Galat menghitung hash {}: {e}", path.display());
            process::exit(1);
        });
        let signature = sign_payload(&priv_key, &version, platform, &sha256).unwrap_or_else(|e| {
            eprintln!("Galat menandatangani {platform}: {e}");
            process::exit(1);
        });
        let url = format!("https://github.com/{repo}/releases/download/{tag}/{file_name}");
        platforms.insert(
            platform.to_string(),
            PlatformAsset {
                url,
                sha256,
                signature,
                size_bytes: Some(size_bytes),
            },
        );
    }

    if platforms.is_empty() {
        eprintln!("Galat: minimal satu artefak (--windows atau --linux) harus diberikan.");
        process::exit(1);
    }

    let manifest = UpdateManifest {
        version: version.clone(),
        released_at: Some(Utc::now().to_rfc3339()),
        notes: notes.trim().to_string(),
        release_url: Some(format!("https://github.com/{repo}/releases/tag/{tag}")),
        platforms,
    };

    let json = serde_json::to_string_pretty(&manifest).unwrap_or_else(|e| {
        eprintln!("Galat serialisasi manifest: {e}");
        process::exit(1);
    });
    fs::write(&output_path, format!("{json}\n")).unwrap_or_else(|e| {
        eprintln!("Galat menulis {}: {e}", output_path.display());
        process::exit(1);
    });
    println!("Manifest v{version} ditulis ke {}", output_path.display());
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        usage();
    };
    match cmd {
        "keygen" => cmd_keygen(),
        "pubkey" => cmd_pubkey(),
        "manifest" => cmd_manifest(&args[1..]),
        _ => usage(),
    }
}
