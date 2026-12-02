use serde::{Deserialize, Serialize};
use std::path::PathBuf;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredCredentials {
    pub username: String,
    pub uid: i32,
    pub ukey: String,
}
const CREDENTIAL_SERVICE: &str = "VERTEXIA Studio";
const CREDENTIAL_ACCOUNT: &str = "studio_auth";
fn credential_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(CREDENTIAL_SERVICE, CREDENTIAL_ACCOUNT).map_err(|e| e.to_string())
}
fn legacy_credential_files() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("vertexia_studio_auth.json"));
        }
    }
    if let Ok(dir) = std::env::current_dir() {
        candidates.push(dir.join("vertexia_studio_auth.json"));
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        candidates.push(PathBuf::from(appdata).join("VERTEXIA").join("studio_auth.json"));
    }
    if let Ok(home) = std::env::var("HOME") {
        candidates.push(PathBuf::from(home.clone()).join(".vertexia").join("studio_auth.json"));
        candidates.push(PathBuf::from(home).join(".config").join("vertexia").join("studio_auth.json"));
    }
    candidates
}
fn delete_legacy_credential_files() {
    for path in legacy_credential_files() {
        let _ = std::fs::remove_file(path);
    }
}
fn load_legacy_credentials() -> Option<StoredCredentials> {
    for path in legacy_credential_files() {
        if path.exists() {
            if let Ok(data) = std::fs::read_to_string(&path) {
                if let Ok(creds) = serde_json::from_str::<StoredCredentials>(&data) {
                    if !creds.ukey.is_empty() {
                        return Some(creds);
                    }
                }
            }
        }
    }
    None
}
pub fn load_studio_credentials() -> Option<StoredCredentials> {
    if let Ok(entry) = credential_entry() {
        if let Ok(secret) = entry.get_password() {
            if let Ok(creds) = serde_json::from_str::<StoredCredentials>(&secret) {
                if !creds.ukey.is_empty() {
                    return Some(creds);
                }
            }
        }
    }
    if let Some(creds) = load_legacy_credentials() {
        let _ = save_studio_credentials(&creds);
        return Some(creds);
    }
    None
}
pub fn save_studio_credentials(creds: &StoredCredentials) -> Result<(), String> {
    let secret = serde_json::to_string(creds).map_err(|e| e.to_string())?;
    credential_entry()?
        .set_password(&secret)
        .map_err(|e| e.to_string())?;
    delete_legacy_credential_files();
    Ok(())
}
pub fn clear_studio_credentials() {
    if let Ok(entry) = credential_entry() {
        let _ = entry.delete_credential();
    }
    delete_legacy_credential_files();
}
