use sha2::{Digest, Sha256};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn read_trimmed(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("No se pudo leer {}: {e}", path.display()))
        .trim()
        .to_string()
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .expect("installer-sakura debe vivir dentro del repositorio");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));

    println!("cargo:rerun-if-env-changed=ETERNAL_PAYLOAD_EXE");
    println!("cargo:rerun-if-env-changed=ETERNAL_ICON_ICO");
    println!("cargo:rerun-if-env-changed=ETERNAL_VERSION");
    println!("cargo:rerun-if-env-changed=ETERNAL_UPSTREAM_TAG");
    println!("cargo:rerun-if-env-changed=ETERNAL_LOGO_B64_PATH");
    println!("cargo:rerun-if-env-changed=ETERNAL_NOTICE_PATH");
    println!("cargo:rerun-if-changed=ui/index.html");

    // 1. Metadata: version & upstream tag
    let version = env::var("ETERNAL_VERSION").unwrap_or_else(|_| {
        let ver_path = repo_root.join("branding/eternal-version.json");
        println!("cargo:rerun-if-changed={}", ver_path.display());
        let raw = fs::read_to_string(&ver_path).unwrap_or_else(|_| r#"{"version":"1.2.08"}"#.into());
        // Simple extraction without adding serde_json to build-dependencies.
        raw.split("\"version\"")
            .nth(1)
            .and_then(|s| s.split('"').nth(1))
            .unwrap_or("1.2.08")
            .to_string()
    });
    let upstream_tag = env::var("ETERNAL_UPSTREAM_TAG").unwrap_or_else(|_| "v0.25.1".to_string());

    // 2. Logo base64 (sanitized to single line)
    let logo_path = env::var("ETERNAL_LOGO_B64_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| repo_root.join("branding/logo.png.b64"));
    println!("cargo:rerun-if-changed={}", logo_path.display());
    let logo_b64: String = read_trimmed(&logo_path)
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();

    // 3. Privacy & license notice
    let notice_path = env::var("ETERNAL_NOTICE_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| repo_root.join("patches/installer_notice.txt"));
    println!("cargo:rerun-if-changed={}", notice_path.display());
    let notice_text = fs::read_to_string(&notice_path)
        .unwrap_or_else(|e| panic!("No se pudo leer {}: {e}", notice_path.display()));

    // 4. Embedded NSIS payload (.exe) or empty placeholder for dry-run / unit tests
    let payload_out = out_dir.join("payload.bin");
    let (payload_sha256, payload_bytes_len, has_payload) = match env::var("ETERNAL_PAYLOAD_EXE") {
        Ok(raw_path) if !raw_path.trim().is_empty() => {
            let p = PathBuf::from(raw_path);
            println!("cargo:rerun-if-changed={}", p.display());
            let bytes = fs::read(&p)
                .unwrap_or_else(|e| panic!("No se pudo leer el instalador NSIS {}: {e}", p.display()));
            assert!(
                bytes.len() >= 1024 && bytes.starts_with(b"MZ"),
                "ETERNAL_PAYLOAD_EXE no parece un ejecutable PE de Windows válido: {}",
                p.display()
            );
            let hash = sha256_hex(&bytes);
            let len = bytes.len();
            fs::write(&payload_out, &bytes).expect("No se pudo copiar payload.bin");
            (hash, len, true)
        }
        _ => {
            fs::write(&payload_out, b"").expect("No se pudo crear payload.bin vacío");
            (sha256_hex(b""), 0usize, false)
        }
    };

    // Write generated constants into OUT_DIR/generated_assets.rs
    let generated = format!(
        "pub const ETERNAL_VERSION: &str = {version:?};\n\
         pub const UPSTREAM_TAG: &str = {upstream_tag:?};\n\
         pub const LOGO_PNG_B64: &str = {logo_b64:?};\n\
         pub const NOTICE_TEXT: &str = {notice_text:?};\n\
         pub const PAYLOAD_SHA256: &str = {payload_sha256:?};\n\
         pub const PAYLOAD_SIZE: usize = {payload_bytes_len};\n\
         pub const HAS_PAYLOAD: bool = {has_payload};\n\
         pub const PAYLOAD_BYTES: &[u8] = include_bytes!(concat!(env!(\"OUT_DIR\"), \"/payload.bin\"));\n"
    );
    fs::write(out_dir.join("generated_assets.rs"), generated)
        .expect("No se pudo escribir generated_assets.rs");

    // 5. Windows executable metadata & Sakura icon
    #[cfg(target_os = "windows")]
    {
        if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut res = winresource::WindowsResource::new();
            res.set("ProductName", "EternalLauncher Sakura Edition");
            res.set("FileDescription", "Instalador de EternalLauncher — Sakura Edition");
            res.set("OriginalFilename", "EternalLauncher-Sakura-Setup.exe");
            res.set("LegalCopyright", "GPL-3.0-only — EternalLauncher");
            if let Ok(ico) = env::var("ETERNAL_ICON_ICO") {
                if !ico.trim().is_empty() && Path::new(&ico).is_file() {
                    println!("cargo:rerun-if-changed={ico}");
                    res.set_icon(&ico);
                }
            }
            if let Err(err) = res.compile() {
                panic!("Error al incrustar recursos de Windows: {err}");
            }
        }
    }
}
