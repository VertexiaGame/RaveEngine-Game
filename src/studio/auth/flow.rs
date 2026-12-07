use super::browser::{open_browser, parse_query_param, try_extract_code_from_args, urlencoding};
use super::credentials::{StoredCredentials, load_studio_credentials, save_studio_credentials};
use bevy::prelude::*;
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, bounded, unbounded};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::time::{Duration, Instant};
pub fn website_base() -> String {
    crate::common::net::api::api_base()
}
pub fn generate_state() -> String {
    let bytes: [u8; 16] = rand::random();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn exchange_code(code: &str) -> Result<StoredCredentials, String> {
    exchange_code_with_base(code, &website_base())
}
#[derive(Resource)]
pub struct StudioAuthFlow {
    pub state: Option<String>,
    pub auth_url: Option<String>,
    pub receiver: Option<Receiver<Result<StoredCredentials, String>>>,
    pub error: Option<String>,
    pub is_polling: bool,
    cancel_callback: Option<Sender<()>>,
}
impl Default for StudioAuthFlow {
    fn default() -> Self {
        Self {
            state: None,
            auth_url: None,
            receiver: None,
            error: None,
            is_polling: false,
            cancel_callback: None,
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
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .map_err(|e| format!("Could not open Studio login callback: {e}"))?;
    let address = listener.local_addr().map_err(|e| e.to_string())?;
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let state = generate_state();
    let auth_url = studio_auth_url(&base, &state, &format!("http://{address}/studio/callback"));
    let (tx, rx) = unbounded();
    let (cancel_callback, cancelled) = bounded(0);
    let expected_state = state.clone();
    std::thread::spawn(move || {
        let _ = tx.send(wait_for_callback(listener, &expected_state, &base, cancelled));
    });
    open_browser(&auth_url);
    flow.state = Some(state);
    flow.auth_url = Some(auth_url);
    flow.receiver = Some(rx);
    flow.error = None;
    flow.is_polling = true;
    flow.cancel_callback = Some(cancel_callback);
    Ok(())
}
fn studio_auth_url(base: &str, state: &str, redirect_uri: &str) -> String {
    format!(
        "{base}/studio/auth?state={}&redirect_uri={}",
        urlencoding(state),
        urlencoding(redirect_uri)
    )
}
fn wait_for_callback(
    listener: TcpListener,
    expected_state: &str,
    base: &str,
    cancelled: Receiver<()>,
) -> Result<StoredCredentials, String> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(300) {
        let mut stream = match listener.accept() {
            Ok((stream, _)) => stream,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if cancelled.recv_timeout(Duration::from_millis(100))
                    != Err(RecvTimeoutError::Timeout)
                {
                    return Err("Studio login was canceled".to_string());
                }
                continue;
            }
            Err(e) => return Err(format!("Could not receive Studio login callback: {e}")),
        };
        let Some(callback) = read_callback(&mut stream, expected_state) else {
            respond_to_callback(&mut stream, "400 Bad Request", "Invalid Studio login callback.");
            continue;
        };
        let result = callback.and_then(|code| exchange_code_with_base(&code, base));
        let message = if result.is_ok() {
            "You are signed in. You can close this tab and return to Studio."
        } else {
            "Sign-in did not complete. Return to Studio to see the result."
        };
        respond_to_callback(&mut stream, "200 OK", message);
        return result;
    }
    Err("Authentication timed out (5 minutes)".to_string())
}
fn read_callback(stream: &mut TcpStream, expected_state: &str) -> Option<Result<String, String>> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
    let mut reader = BufReader::new(stream.take(16 * 1024));
    let mut request_line = String::new();
    reader.read_line(&mut request_line).ok()?;
    let mut request = request_line.split_whitespace();
    if request.next()? != "GET" {
        return None;
    }
    let query = request.next()?.strip_prefix("/studio/callback?")?;
    if parse_query_param(query, "state").as_deref()? != expected_state {
        return None;
    }
    let mut header = String::new();
    loop {
        header.clear();
        if reader.read_line(&mut header).ok()? == 0 {
            return None;
        }
        if header == "\r\n" {
            break;
        }
    }
    if parse_query_param(query, "error").as_deref() == Some("access_denied") {
        return Some(Err("Studio login was denied".to_string()));
    }
    parse_query_param(query, "code")
        .filter(|code| !code.is_empty())
        .map(Ok)
}
fn respond_to_callback(stream: &mut TcpStream, status: &str, message: &str) {
    let _ = stream.set_write_timeout(Some(Duration::from_secs(1)));
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{message}",
        message.len()
    );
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
                    flow.polling_state();
                }
            }
            return;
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
        self.cancel_callback.take();
        self.auth_url = None;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_login_uses_loopback_redirect() {
        let callback = "http://127.0.0.1:49152/studio/callback";
        let base = crate::common::net::api::API_BASE_URL;
        let url = reqwest::Url::parse(&studio_auth_url(base, "test-state", callback)).unwrap();
        assert_eq!(url.origin().ascii_serialization(), base);
        assert_eq!(url.path(), "/studio/auth");
        assert!(
            url.query_pairs()
                .any(|(key, value)| key == "redirect_uri" && value == callback)
        );
    }

    #[test]
    fn studio_callback_ignores_wrong_state_and_handles_denial() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let (_cancel, cancelled) = bounded(0);
        let worker =
            std::thread::spawn(move || wait_for_callback(listener, "expected", "", cancelled));
        let client = reqwest::blocking::Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap();
        let url = format!("http://{address}/studio/callback");
        let unexpected = client
            .get(format!("{url}?state=wrong&code=test"))
            .send()
            .unwrap();
        assert_eq!(unexpected.status(), 400);
        let denied = client
            .get(format!("{url}?state=expected&error=access_denied"))
            .send()
            .unwrap();
        assert_eq!(denied.status(), 200);
        assert_eq!(worker.join().unwrap().unwrap_err(), "Studio login was denied");
    }
}
