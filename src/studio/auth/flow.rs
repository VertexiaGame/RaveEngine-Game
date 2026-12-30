use super::browser::{open_browser, parse_query_param, urlencoding};
use super::credentials::{StoredCredentials, load_studio_credentials, save_studio_credentials};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use bevy::prelude::*;
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, TryRecvError, bounded};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::time::{Duration, Instant};
pub fn website_base() -> String {
    crate::common::net::api::api_base()
}
#[derive(Resource)]
pub struct StudioAuthFlow {
    pub auth_url: Option<String>,
    auth_url_receiver: Option<Receiver<String>>,
    receiver: Option<Receiver<Result<StoredCredentials, String>>>,
    pub error: Option<String>,
    pub is_polling: bool,
    _cancel_callback: Option<Sender<()>>,
}
impl Default for StudioAuthFlow {
    fn default() -> Self {
        Self {
            auth_url: None,
            auth_url_receiver: None,
            receiver: None,
            error: None,
            is_polling: false,
            _cancel_callback: None,
        }
    }
}
#[derive(Resource, Default, Debug, Clone)]
pub struct StudioAuthStore {
    pub credentials: Option<StoredCredentials>,
}
impl StudioAuthStore {
    pub fn is_logged_in(&self) -> bool {
        self.credentials
            .as_ref()
            .is_some_and(|c| !c.ukey.is_empty())
    }
}
pub const LOGIN_REQUIRED_TOOLTIP: &str =
    "This element cannot be inserted or updated because you are not logged in into VERTEXIA.";
pub fn init_studio_auth(mut store: ResMut<StudioAuthStore>, mut flow: ResMut<StudioAuthFlow>) {
    store.credentials = load_studio_credentials();
    *flow = StudioAuthFlow::default();
}
pub fn start_studio_auth_flow(flow: &mut StudioAuthFlow) -> Result<(), String> {
    start_studio_auth_flow_with_base(flow, &website_base())
}
pub fn start_studio_auth_flow_with_base(
    flow: &mut StudioAuthFlow,
    base: &str,
) -> Result<(), String> {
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
    let (result_tx, result_rx) = bounded(1);
    let (url_tx, url_rx) = bounded(1);
    let (cancel_callback, cancelled) = bounded(0);
    std::thread::spawn(move || {
        let result = (|| {
            let client = reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(10))
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .map_err(|e| format!("Could not create Studio login client: {e}"))?;
            let verifier = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
            let redirect_uri = format!("http://{address}/studio/callback");
            let state = register_authorization(&client, &base, &redirect_uri, &verifier)?;
            url_tx
                .send(studio_auth_url(&base, &state))
                .map_err(|_| "Studio login was canceled".to_string())?;
            wait_for_callback(listener, &state, cancelled, |code| {
                exchange_code(&client, &base, code, &verifier)
            })
        })();
        let _ = result_tx.send(result);
    });
    *flow = StudioAuthFlow {
        auth_url_receiver: Some(url_rx),
        receiver: Some(result_rx),
        is_polling: true,
        _cancel_callback: Some(cancel_callback),
        ..Default::default()
    };
    Ok(())
}

fn studio_auth_url(base: &str, state: &str) -> String {
    format!("{base}/studio/auth?state={}", urlencoding(state))
}

fn register_authorization(
    client: &reqwest::blocking::Client,
    base: &str,
    redirect_uri: &str,
    verifier: &str,
) -> Result<String, String> {
    #[derive(serde::Deserialize)]
    struct Authorization {
        state: String,
    }

    let response = client
        .post(format!("{base}/api/v1/studio/start"))
        .json(&serde_json::json!({
            "redirect_uri": redirect_uri,
            "code_challenge": URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())),
        }))
        .send()
        .map_err(|e| format!("Could not start Studio sign-in: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Could not start Studio sign-in ({})",
            response.status()
        ));
    }
    let authorization: Authorization = response
        .json()
        .map_err(|_| "Invalid Studio authorization response".to_string())?;
    if authorization.state.len() != 64
        || !authorization
            .state
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("Invalid Studio authorization state".to_string());
    }
    Ok(authorization.state)
}
fn wait_for_callback(
    listener: TcpListener,
    expected_state: &str,
    cancelled: Receiver<()>,
    exchange: impl FnOnce(&str) -> Result<StoredCredentials, String>,
) -> Result<StoredCredentials, String> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(300) {
        if cancelled.try_recv() != Err(TryRecvError::Empty) {
            return Err("Studio login was canceled".to_string());
        }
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
            respond_to_callback(
                &mut stream,
                "400 Bad Request",
                "Invalid Studio login callback.",
            );
            continue;
        };
        if cancelled.try_recv() != Err(TryRecvError::Empty) {
            return Err("Studio login was canceled".to_string());
        }
        let result = callback.and_then(|code| exchange(&code));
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
fn exchange_code(
    client: &reqwest::blocking::Client,
    base: &str,
    code: &str,
    verifier: &str,
) -> Result<StoredCredentials, String> {
    let response = client
        .post(format!("{base}/api/v1/studio/exchange"))
        .json(&serde_json::json!({ "code": code, "code_verifier": verifier }))
        .send()
        .map_err(|e| format!("Studio code exchange failed: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Studio code exchange failed ({})",
            response.status()
        ));
    }
    let credentials: StoredCredentials = response
        .json()
        .map_err(|_| "Invalid Studio credentials response".to_string())?;
    if credentials.ukey.is_empty() {
        return Err("Missing Studio credentials".to_string());
    }
    Ok(credentials)
}
pub fn poll_studio_auth_flow(
    mut flow: ResMut<StudioAuthFlow>,
    mut store: ResMut<StudioAuthStore>,
    mut next_onboarding: ResMut<NextState<crate::studio::tools::OnboardingState>>,
    onboarding: Res<State<crate::studio::tools::OnboardingState>>,
) {
    if let Some(receiver) = flow.auth_url_receiver.as_ref()
        && let Ok(url) = receiver.try_recv()
    {
        open_browser(&url);
        flow.auth_url = Some(url);
        flow.auth_url_receiver = None;
    }
    if let Some(receiver) = flow.receiver.as_ref() {
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err("Studio sign-in stopped unexpectedly".to_string())
            }
        };
        *flow = StudioAuthFlow::default();
        match result {
            Ok(creds) => {
                let _ = save_studio_credentials(&creds);
                store.credentials = Some(creds);
                if *onboarding.get() == crate::studio::tools::OnboardingState::Login {
                    next_onboarding.set(crate::studio::tools::OnboardingState::Inactive);
                }
            }
            Err(e) => flow.error = Some(e),
        }
    }
    if store.credentials.is_none() {
        store.credentials = load_studio_credentials();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn studio_login_url_only_contains_the_registered_state() {
        let base = crate::common::net::api::API_BASE_URL;
        let url = reqwest::Url::parse(&studio_auth_url(base, "test-state")).unwrap();
        assert_eq!(url.origin().ascii_serialization(), base);
        assert_eq!(url.path(), "/studio/auth");
        assert_eq!(url.query(), Some("state=test-state"));
    }

    #[test]
    fn studio_callback_ignores_wrong_state_and_handles_denial() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let address = listener.local_addr().unwrap();
        let (_cancel, cancelled) = bounded(0);
        let worker = std::thread::spawn(move || {
            wait_for_callback(listener, "expected", cancelled, |_| {
                panic!("unexpected exchange")
            })
        });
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
        assert_eq!(
            worker.join().unwrap().unwrap_err(),
            "Studio login was denied"
        );
    }
}
