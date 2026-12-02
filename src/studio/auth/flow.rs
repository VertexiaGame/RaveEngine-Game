use super::browser::{open_browser, try_extract_code_from_args, urlencoding};
use super::credentials::{StoredCredentials, load_studio_credentials, save_studio_credentials};
use bevy::prelude::*;
use crossbeam_channel::{Receiver, Sender, unbounded};
use std::time::{Duration, Instant};
pub fn website_base() -> String {
    crate::common::net::api::api_base()
}
pub fn generate_state() -> String {
    let bytes: [u8; 16] = rand::random();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn exchange_code(code: &str) -> Result<StoredCredentials, String> {
    let base = website_base();
    let url = format!("{base}/api/v1/studio/exchange");
    let client = crate::common::net::api::blocking_client(Duration::from_secs(10))?;
    let resp = client
        .post(&url)
        .json(&serde_json::json!({ "code": code }))
        .send()
        .map_err(|e| format!("exchange request failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().map_err(|e| format!("read exchange response: {e}"))?;
    if !status.is_success() {
        return Err(format!("exchange failed {status}: {body}"));
    }
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let ukey = v.get("ukey").and_then(|x| x.as_str()).ok_or("missing ukey")?.to_string();
    let username = v.get("username").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let uid = v.get("uid").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
    Ok(StoredCredentials { username, uid, ukey })
}
#[derive(Resource)]
pub struct StudioAuthFlow {
    pub state: Option<String>,
    pub redirect_uri: Option<String>,
    pub receiver: Option<Receiver<Result<StoredCredentials, String>>>,
    pub error: Option<String>,
    pub waiting_since: Option<Instant>,
    pub is_polling: bool,
}
impl Default for StudioAuthFlow {
    fn default() -> Self {
        Self {
            state: None,
            redirect_uri: None,
            receiver: None,
            error: None,
            waiting_since: None,
            is_polling: false,
        }
    }
}
#[derive(Resource, Default, Debug, Clone)]
pub struct StudioAuthStore {
    pub credentials: Option<StoredCredentials>,
}
impl StudioAuthStore {
    pub fn is_logged_in(&self) -> bool {
        self.credentials.as_ref().is_some_and(|c| !c.ukey.is_empty())
    }
}
pub const LOGIN_REQUIRED_TOOLTIP: &str =
    "This element cannot be inserted or updated because you are not logged in into VERTEXIA.";
pub fn init_studio_auth(mut store: ResMut<StudioAuthStore>, mut flow: ResMut<StudioAuthFlow>) {
    let creds = load_studio_credentials();
    store.credentials = creds.clone();
    *flow = StudioAuthFlow::default();
    if let Some((code, _state)) = try_extract_code_from_args() {
        match exchange_code(&code) {
            Ok(new_creds) => {
                let _ = save_studio_credentials(&new_creds);
                store.credentials = Some(new_creds);
            }
            Err(e) => {
                bevy::log::warn!("Failed to exchange URI code: {e}");
                flow.error = Some(e);
            }
        }
    }
    #[cfg(target_os = "windows")]
    {
        let _ = try_register_uri_scheme();
    }
}
#[cfg(target_os = "windows")]
fn try_register_uri_scheme() -> Result<(), String> {
    use std::process::Command;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_str = exe.display().to_string();
    let ps_script = format!(
        "$p='HKCU:\\Software\\Classes\\vertexia-studio'; if(!(Test-Path $p)){{New-Item -Path $p -Force | Out-Null}}; Set-ItemProperty -Path $p -Name '(Default)' -Value 'URL:VERTEXIA Studio'; Set-ItemProperty -Path $p -Name 'URL Protocol' -Value ''; $c=\"$p\\shell\\open\\command\"; if(!(Test-Path $c)){{New-Item -Path $c -Force | Out-Null}}; Set-ItemProperty -Path $c -Name '(Default)' -Value '\"{exe_str}\" \"%1\"'; $p2='HKCU:\\Software\\Classes\\vertexia'; if(!(Test-Path $p2)){{New-Item -Path $p2 -Force | Out-Null}}; Set-ItemProperty -Path $p2 -Name '(Default)' -Value 'URL:VERTEXIA'; Set-ItemProperty -Path $p2 -Name 'URL Protocol' -Value ''; $c2=\"$p2\\shell\\open\\command\"; if(!(Test-Path $c2)){{New-Item -Path $c2 -Force | Out-Null}}; Set-ItemProperty -Path $c2 -Name '(Default)' -Value '\"{exe_str}\" \"%1\"'",
    );
    let _ = Command::new("powershell")
        .args(["-NoProfile", "-Command", &ps_script])
        .output();
    Ok(())
}
pub fn start_studio_auth_flow(flow: &mut StudioAuthFlow) -> Result<(), String> {
    start_studio_auth_flow_with_base(flow, &website_base())
}
pub fn start_studio_auth_flow_with_base(flow: &mut StudioAuthFlow, base: &str) -> Result<(), String> {
    let trimmed = base.trim().trim_end_matches('/').to_string();
    let base = if trimmed.is_empty() {
        website_base()
    } else {
        trimmed
    };
    let state = generate_state();
    let (tx, rx): (Sender<Result<StoredCredentials, String>>, Receiver<Result<StoredCredentials, String>>) = unbounded();
    let redirect_uri = format!("{base}/studio/callback");
    let state_clone = state.clone();
    let base_clone = base.clone();
    std::thread::spawn(move || {
        run_polling_only(state_clone, tx, base_clone);
    });
    let website = base.clone();
    let auth_url = format!(
        "{website}/studio/auth?state={}&redirect_uri={}",
        urlencoding(&state),
        urlencoding(&redirect_uri)
    );
    open_browser(&auth_url);
    flow.state = Some(state.clone());
    flow.redirect_uri = Some(redirect_uri);
    flow.receiver = Some(rx);
    flow.error = None;
    flow.waiting_since = Some(Instant::now());
    flow.is_polling = true;
    Ok(())
}
fn run_polling_only(expected_state: String, tx: Sender<Result<StoredCredentials, String>>, website_base: String) {
    let start = Instant::now();
    let timeout = Duration::from_secs(300);
    let mut last_poll = Instant::now() - Duration::from_secs(2);
    loop {
        if start.elapsed() > timeout {
            let _ = tx.send(Err("Authentication timed out (5 minutes)".to_string()));
            break;
        }
        if last_poll.elapsed() >= Duration::from_secs(2) {
            last_poll = Instant::now();
            if let Some(code) = poll_for_code(&expected_state, &website_base) {
                match exchange_code_with_base(&code, &website_base) {
                    Ok(creds) => {
                        let _ = tx.send(Ok(creds));
                        break;
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e));
                        break;
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}
fn poll_for_code(state: &str, base: &str) -> Option<String> {
    let url = format!("{base}/api/v1/studio/poll?state={}", urlencoding(state));
    let client = crate::common::net::api::blocking_client(Duration::from_secs(3)).ok()?;
    let resp = client.get(&url).send().ok()?;
    let body = resp.text().ok()?;
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    if v.get("status").and_then(|x| x.as_str()) == Some("authorized") {
        v.get("code").and_then(|x| x.as_str()).map(|s| s.to_string())
    } else {
        None
    }
}
fn exchange_code_with_base(code: &str, base: &str) -> Result<StoredCredentials, String> {
    let url = format!("{base}/api/v1/studio/exchange");
    let client = crate::common::net::api::blocking_client(Duration::from_secs(10))?;
    let resp = client
        .post(&url)
        .json(&serde_json::json!({ "code": code }))
        .send()
        .map_err(|e| format!("exchange request failed: {e}"))?;
    let status = resp.status();
    let body = resp.text().map_err(|e| format!("read exchange response: {e}"))?;
    if !status.is_success() {
        return Err(format!("exchange failed {status}: {body}"));
    }
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let ukey = v.get("ukey").and_then(|x| x.as_str()).ok_or("missing ukey")?.to_string();
    let username = v.get("username").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let uid = v.get("uid").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
    Ok(StoredCredentials { username, uid, ukey })
}
pub fn poll_studio_auth_flow(
    mut flow: ResMut<StudioAuthFlow>,
    mut store: ResMut<StudioAuthStore>,
    mut next_onboarding: ResMut<NextState<crate::studio::tools::OnboardingState>>,
    onboarding: Res<State<crate::studio::tools::OnboardingState>>,
) {
    if let Some(receiver) = flow.receiver.as_ref() {
        if let Ok(result) = receiver.try_recv() {
            match result {
                Ok(creds) => {
                    let _ = save_studio_credentials(&creds);
                    store.credentials = Some(creds);
                    flow.error = None;
                    flow.state = None;
                    flow.receiver = None;
                    flow.polling_state();
                    if *onboarding.get() == crate::studio::tools::OnboardingState::Login {
                        next_onboarding.set(crate::studio::tools::OnboardingState::Inactive);
                    }
                }
                Err(e) => {
                    flow.error = Some(e);
                    flow.receiver = None;
                    flow.state = None;
                    flow.is_polling = false;
                    flow.waiting_since = None;
                }
            }
            return;
        }
    }
    if flow.is_polling {
        if let Some(start) = flow.waiting_since {
            if start.elapsed() > Duration::from_secs(300) {
                flow.error = Some("Authentication timed out".to_string());
                flow.state = None;
                flow.receiver = None;
                flow.is_polling = false;
                flow.waiting_since = None;
                return;
            }
        }
    }
    if flow.state.is_none() && flow.receiver.is_none() {
        if let Some(creds) = load_studio_credentials() {
            if store.credentials.is_none() {
                store.credentials = Some(creds);
            }
        }
        if store.credentials.is_some() && *onboarding.get() == crate::studio::tools::OnboardingState::Login && flow.error.is_none() {
        }
    }
}
trait FlowExt {
    fn polling_state(&mut self);
}
impl FlowExt for StudioAuthFlow {
    fn polling_state(&mut self) {
        self.waiting_since = None;
        self.is_polling = false;
    }
}
pub fn check_uri_auth_on_update(
    mut store: ResMut<StudioAuthStore>,
    mut flow: ResMut<StudioAuthFlow>,
    mut next: ResMut<NextState<crate::studio::tools::OnboardingState>>,
    state: Res<State<crate::studio::tools::OnboardingState>>,
) {
    if let Some((code, _)) = try_extract_code_from_args() {
        if store.credentials.is_none() {
            if let Ok(creds) = exchange_code(&code) {
                let _ = save_studio_credentials(&creds);
                store.credentials = Some(creds);
                flow.error = None;
                if *state.get() == crate::studio::tools::OnboardingState::Login {
                    next.set(crate::studio::tools::OnboardingState::Inactive);
                }
            }
        }
    }
}
