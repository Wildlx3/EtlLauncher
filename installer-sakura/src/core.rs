use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct InstallerConfig {
    pub version: &'static str,
    pub upstream_tag: &'static str,
    pub logo_data_uri: String,
    pub notice_text: &'static str,
    pub default_install_dir: String,
    pub payload_size_mb: String,
    pub has_payload: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum UiCommand {
    Drag,
    Minimize,
    Close,
    Browse,
    Install {
        custom_dir: Option<String>,
    },
    OpenClassic,
    Launch {
        custom_dir: Option<String>,
    },
}

pub fn sha256_hex(bytes: &[u8]) -> String {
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

pub fn verify_payload_sha256(bytes: &[u8], expected_hex: &str) -> Result<(), String> {
    let actual = sha256_hex(bytes);
    if actual.eq_ignore_ascii_case(expected_hex) {
        Ok(())
    } else {
        Err(format!(
            "La suma SHA-256 del paquete interno no coincide (esperado {}, obtenido {}).",
            &expected_hex[..expected_hex.len().min(12)],
            &actual[..actual.len().min(12)]
        ))
    }
}

/// Validates a user-selected Windows installation path before passing it to NSIS `/D=`.
pub fn validate_install_dir(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        return Err("La carpeta de instalación no puede estar vacía.".to_string());
    }
    if trimmed.len() > 200 {
        return Err("La ruta de instalación es demasiado larga.".to_string());
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || matches!(c, '"' | '<' | '>' | '|' | '*' | '?'))
    {
        return Err("La ruta contiene caracteres no permitidos.".to_string());
    }
    let normalized = trimmed.replace('/', "\\");
    let bytes = normalized.as_bytes();
    let has_drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && bytes[2] == b'\\';
    if !has_drive {
        return Err("Elige una carpeta absoluta en un disco local (por ejemplo, C:\\EternalLauncher).".to_string());
    }
    if normalized.split('\\').any(|part| part == "..") {
        return Err("La ruta no puede contener segmentos '..'.".to_string());
    }
    Ok(normalized)
}

/// Builds the NSIS silent argument string for `/D=<dir>` when a custom folder is chosen.
/// NSIS requires `/D=` to be the last parameter and unquoted even if the path has spaces.
pub fn build_nsis_dir_arg(custom_dir: Option<&str>) -> Result<Option<String>, String> {
    match custom_dir {
        None => Ok(None),
        Some(raw) if raw.trim().is_empty() => Ok(None),
        Some(raw) => {
            let valid = validate_install_dir(raw)?;
            Ok(Some(format!("/D={valid}")))
        }
    }
}

/// Returns candidate paths where EternalLauncher.exe may be located after NSIS finishes.
pub fn candidate_launcher_paths(
    custom_dir: Option<&str>,
    local_app_data: Option<&str>,
    program_files: Option<&str>,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(dir) = custom_dir.filter(|s| !s.trim().is_empty()) {
        out.push(Path::new(dir.trim()).join("EternalLauncher.exe"));
    }
    if let Some(local) = local_app_data.filter(|s| !s.trim().is_empty()) {
        out.push(Path::new(local).join("EternalLauncher").join("EternalLauncher.exe"));
        out.push(
            Path::new(local)
                .join("Programs")
                .join("EternalLauncher")
                .join("EternalLauncher.exe"),
        );
    }
    if let Some(pf) = program_files.filter(|s| !s.trim().is_empty()) {
        out.push(Path::new(pf).join("EternalLauncher").join("EternalLauncher.exe"));
    }
    out
}

/// Escapes JSON so it can be safely embedded inside an inline HTML `<script>` block.
pub fn escape_json_for_script(json: &str) -> String {
    json.replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// Renders the final HTML document by injecting the escaped bootstrap configuration.
pub fn render_installer_html(template: &str, config: &InstallerConfig) -> String {
    let json = serde_json::to_string(config).expect("InstallerConfig serializable");
    let safe_json = escape_json_for_script(&json);
    template.replace("__ETERNAL_INSTALLER_CONFIG__", &safe_json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_sha256_correctly() {
        let bytes = b"eternal-sakura-payload";
        let expected = sha256_hex(bytes);
        assert!(verify_payload_sha256(bytes, &expected).is_ok());
        assert!(verify_payload_sha256(b"tampered", &expected).is_err());
    }

    #[test]
    fn validates_windows_install_paths() {
        assert_eq!(
            validate_install_dir("C:\\Users\\Wild\\EternalLauncher\\").unwrap(),
            "C:\\Users\\Wild\\EternalLauncher"
        );
        assert_eq!(
            validate_install_dir("D:/Games/Eternal Launcher").unwrap(),
            "D:\\Games\\Eternal Launcher"
        );
        assert!(validate_install_dir("").is_err());
        assert!(validate_install_dir("relative\\path").is_err());
        assert!(validate_install_dir("\\\\server\\share\\Eternal").is_err());
        assert!(validate_install_dir("C:\\Users\\..\\Windows").is_err());
        assert!(validate_install_dir("C:\\Bad\"Quote").is_err());
    }

    #[test]
    fn builds_nsis_dir_arg_only_when_custom() {
        assert_eq!(build_nsis_dir_arg(None).unwrap(), None);
        assert_eq!(build_nsis_dir_arg(Some("   ")).unwrap(), None);
        assert_eq!(
            build_nsis_dir_arg(Some("D:\\Eternal Launcher")).unwrap(),
            Some("/D=D:\\Eternal Launcher".to_string())
        );
    }

    #[test]
    fn escapes_script_breaking_characters() {
        let escaped = escape_json_for_script(r#"{"text":"</script><img src=x>"}"#);
        assert!(!escaped.contains("</script>"));
        assert!(escaped.contains("\\u003c/script\\u003e"));
    }

    #[test]
    fn lists_candidate_launcher_paths_in_priority_order() {
        let paths = candidate_launcher_paths(
            Some("D:\\Custom\\Eternal"),
            Some("C:\\Users\\Test\\AppData\\Local"),
            Some("C:\\Program Files"),
        );
        assert_eq!(paths[0], PathBuf::from("D:\\Custom\\Eternal").join("EternalLauncher.exe"));
        assert!(paths.len() == 4);
    }

    #[test]
    fn renders_config_and_parses_ipc_commands() {
        let cfg = InstallerConfig {
            version: "1.2.08",
            upstream_tag: "v0.25.1",
            logo_data_uri: "data:image/png;base64,AA==".to_string(),
            notice_text: "Privacidad </script>",
            default_install_dir: "C:\\EternalLauncher".to_string(),
            payload_size_mb: "32.5 MiB".to_string(),
            has_payload: true,
        };
        let rendered = render_installer_html("<script>const C=__ETERNAL_INSTALLER_CONFIG__;</script>", &cfg);
        assert!(rendered.contains("1.2.08"));
        assert!(!rendered.contains("Privacidad </script>"));

        let parsed: UiCommand = serde_json::from_str(r#"{"cmd":"install","custom_dir":"D:\\Eternal"}"#).unwrap();
        assert!(matches!(parsed, UiCommand::Install { custom_dir: Some(ref d) } if d == "D:\\Eternal"));
    }
}
