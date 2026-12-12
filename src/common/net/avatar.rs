use bevy::prelude::*;
use serde::{Deserialize, Serialize};

pub const AVATAR_MAX_ASSET_BYTES: usize = 8 << 20;

pub const DEFAULT_HEAD_COLOR: &str = "f3b700";
pub const DEFAULT_ARM_COLOR: &str = "f3b700";
pub const DEFAULT_TORSO_COLOR: &str = "c60000";
pub const DEFAULT_LEG_COLOR: &str = "650013";

#[derive(Component, Serialize, Deserialize, Clone, Debug, PartialEq, Reflect)]
#[reflect(Component)]
pub struct AvatarAppearance {
    pub uid: i32,
    #[serde(default = "def_head")]
    pub head_color: String,
    #[serde(default = "def_torso")]
    pub torso_color: String,
    #[serde(default = "def_arm")]
    pub larm_color: String,
    #[serde(default = "def_arm")]
    pub rarm_color: String,
    #[serde(default = "def_leg")]
    pub lleg_color: String,
    #[serde(default = "def_leg")]
    pub rleg_color: String,
    #[serde(default)]
    pub face: i32,
    #[serde(default)]
    pub shirt: i32,
    #[serde(default)]
    pub pants: i32,
    #[serde(default)]
    pub tshirt: i32,
    #[serde(default)]
    pub tool: i32,
    #[serde(default)]
    pub hat1: i32,
    #[serde(default)]
    pub hat2: i32,
    #[serde(default)]
    pub hat3: i32,
    #[serde(default)]
    pub hat4: i32,
    #[serde(default)]
    pub hat5: i32,
}

fn def_head() -> String {
    DEFAULT_HEAD_COLOR.to_string()
}
fn def_torso() -> String {
    DEFAULT_TORSO_COLOR.to_string()
}
fn def_arm() -> String {
    DEFAULT_ARM_COLOR.to_string()
}
fn def_leg() -> String {
    DEFAULT_LEG_COLOR.to_string()
}

impl Default for AvatarAppearance {
    fn default() -> Self {
        Self {
            uid: 0,
            head_color: DEFAULT_HEAD_COLOR.to_string(),
            torso_color: DEFAULT_TORSO_COLOR.to_string(),
            larm_color: DEFAULT_ARM_COLOR.to_string(),
            rarm_color: DEFAULT_ARM_COLOR.to_string(),
            lleg_color: DEFAULT_LEG_COLOR.to_string(),
            rleg_color: DEFAULT_LEG_COLOR.to_string(),
            face: 0,
            shirt: 0,
            pants: 0,
            tshirt: 0,
            tool: 0,
            hat1: 0,
            hat2: 0,
            hat3: 0,
            hat4: 0,
            hat5: 0,
        }
    }
}

impl AvatarAppearance {
    pub fn for_uid(uid: i32) -> Self {
        Self {
            uid,
            ..Default::default()
        }
    }

    pub fn hats(&self) -> [i32; 5] {
        [self.hat1, self.hat2, self.hat3, self.hat4, self.hat5]
    }

    pub fn remove_hat(&mut self, id: i32) -> bool {
        let slots = [
            &mut self.hat1,
            &mut self.hat2,
            &mut self.hat3,
            &mut self.hat4,
            &mut self.hat5,
        ];
        let Some(slot) = slots.into_iter().find(|slot| id > 0 && **slot == id) else {
            return false;
        };
        *slot = 0;
        true
    }

    pub fn clean_hex(hex: &str) -> String {
        let text = hex.trim().trim_start_matches('#').to_lowercase();
        if text.len() == 6 && text.chars().all(|c| c.is_ascii_hexdigit()) {
            text
        } else {
            DEFAULT_HEAD_COLOR.to_string()
        }
    }

    pub fn hex_to_color(hex: &str, fallback: [f32; 3]) -> Color {
        let text = hex.trim().trim_start_matches('#');
        if text.len() == 6 && text.is_ascii() {
            if let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&text[0..2], 16),
                u8::from_str_radix(&text[2..4], 16),
                u8::from_str_radix(&text[4..6], 16),
            ) {
                return Color::srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
            }
        }
        Color::srgb(fallback[0], fallback[1], fallback[2])
    }

    pub fn head(&self) -> Color {
        Self::hex_to_color(&self.head_color, [0.95, 0.72, 0.0])
    }
    pub fn torso(&self) -> Color {
        Self::hex_to_color(&self.torso_color, [0.78, 0.0, 0.0])
    }
    pub fn left_arm(&self) -> Color {
        Self::hex_to_color(&self.larm_color, [0.95, 0.72, 0.0])
    }
    pub fn right_arm(&self) -> Color {
        Self::hex_to_color(&self.rarm_color, [0.95, 0.72, 0.0])
    }
    pub fn left_leg(&self) -> Color {
        Self::hex_to_color(&self.lleg_color, [0.4, 0.0, 0.07])
    }
    pub fn right_leg(&self) -> Color {
        Self::hex_to_color(&self.rleg_color, [0.4, 0.0, 0.07])
    }

    pub fn needed_keys(&self) -> Vec<String> {
        self.needed_assets().map(|key| key.to_string()).collect()
    }

    pub fn needed_assets(&self) -> impl Iterator<Item = AssetKey> {
        use ShopItem::*;
        [
            (Face, self.face),
            (Shirt, self.shirt),
            (Pants, self.pants),
            (TShirt, self.tshirt),
        ]
        .into_iter()
        .chain(self.hats().map(|id| (Hat, id)))
        .chain([(Tool, self.tool)])
        .flat_map(|(item, id)| [item.mesh(id), item.texture(id)].into_iter().flatten())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShopItem {
    Face,
    Shirt,
    Pants,
    TShirt,
    Hat,
    Tool,
}

impl ShopItem {
    fn parse(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "face" | "faces" => Some(Self::Face),
            "shirt" | "shirts" => Some(Self::Shirt),
            "pant" | "pants" => Some(Self::Pants),
            "tshirt" | "tshirts" => Some(Self::TShirt),
            "hat" | "hats" => Some(Self::Hat),
            "gear" | "tool" | "tools" => Some(Self::Tool),
            _ => None,
        }
    }

    fn directory(self) -> &'static str {
        match self {
            Self::Face => "faces",
            Self::Shirt => "shirts",
            Self::Pants => "pants",
            Self::TShirt => "tshirts",
            Self::Hat => "hat",
            Self::Tool => "gear",
        }
    }

    fn has_mesh(self) -> bool {
        matches!(self, Self::Hat | Self::Tool)
    }

    pub fn texture(self, id: i32) -> Option<AssetKey> {
        (id > 0).then_some(AssetKey {
            kind: AssetKind::Texture,
            item: self,
            id,
        })
    }

    pub fn mesh(self, id: i32) -> Option<AssetKey> {
        (id > 0 && self.has_mesh()).then_some(AssetKey {
            kind: AssetKind::Mesh,
            item: self,
            id,
        })
    }
}

pub fn shop_kind(item_type: &str) -> String {
    ShopItem::parse(item_type).map_or_else(
        || item_type.trim().to_lowercase(),
        |item| item.directory().to_string(),
    )
}

pub fn texture_key(item_type: &str, id: i32) -> String {
    format!("texture:{}:{}", shop_kind(item_type), id)
}

pub fn mesh_key(item_type: &str, id: i32) -> String {
    format!("mesh:{}:{}", shop_kind(item_type), id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetKind {
    Texture,
    Mesh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AssetKey {
    kind: AssetKind,
    item: ShopItem,
    id: i32,
}

impl AssetKey {
    pub fn kind(self) -> AssetKind {
        self.kind
    }

    pub fn is_optional_texture(self) -> bool {
        self.kind == AssetKind::Texture && self.item.has_mesh()
    }

    pub fn url(self) -> String {
        self.url_at(&crate::common::net::api::api_base())
    }

    fn url_at(self, base: &str) -> String {
        let ext = match self.kind {
            AssetKind::Texture => "png",
            AssetKind::Mesh => "obj",
        };
        format!(
            "{base}/assets/uploads/shop/{}/{}.{ext}",
            self.item.directory(),
            self.id
        )
    }
}

impl std::fmt::Display for AssetKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kind = match self.kind {
            AssetKind::Texture => "texture",
            AssetKind::Mesh => "mesh",
        };
        write!(f, "{kind}:{}:{}", self.item.directory(), self.id)
    }
}

pub fn parse_key(key: &str) -> Option<AssetKey> {
    let (kind, rest) = key.trim().split_once(':')?;
    let (item, id) = rest.split_once(':')?;
    let item = ShopItem::parse(item)?;
    let id = id.parse().ok()?;
    match kind {
        "texture" => item.texture(id),
        "mesh" => item.mesh(id),
        _ => None,
    }
}

#[derive(Deserialize, Debug, Clone, Default)]
struct AvatarJson {
    #[serde(default = "def_head")]
    head_color: String,
    #[serde(default = "def_torso")]
    torso_color: String,
    #[serde(default = "def_arm")]
    larm_color: String,
    #[serde(default = "def_arm")]
    rarm_color: String,
    #[serde(default = "def_leg")]
    lleg_color: String,
    #[serde(default = "def_leg")]
    rleg_color: String,
    #[serde(default)]
    face: i32,
    #[serde(default)]
    face_id: i32,
    #[serde(default)]
    shirt: i32,
    #[serde(default)]
    pants: i32,
    #[serde(default)]
    tshirt: i32,
    #[serde(default)]
    tool: i32,
    #[serde(default)]
    hat1: i32,
    #[serde(default)]
    hat2: i32,
    #[serde(default)]
    hat3: i32,
    #[serde(default)]
    hat4: i32,
    #[serde(default)]
    hat5: i32,
}

#[derive(Deserialize, Debug, Clone)]
struct AvatarBundleJson {
    uid: i32,
    #[serde(default)]
    username: String,
    #[serde(default)]
    avatar: AvatarJson,
}

fn from_json(uid: i32, data: AvatarJson) -> AvatarAppearance {
    let face = if data.face != 0 {
        data.face
    } else {
        data.face_id
    };
    AvatarAppearance {
        uid,
        head_color: AvatarAppearance::clean_hex(&data.head_color),
        torso_color: AvatarAppearance::clean_hex(&data.torso_color),
        larm_color: AvatarAppearance::clean_hex(&data.larm_color),
        rarm_color: AvatarAppearance::clean_hex(&data.rarm_color),
        lleg_color: AvatarAppearance::clean_hex(&data.lleg_color),
        rleg_color: AvatarAppearance::clean_hex(&data.rleg_color),
        face: face.max(0),
        shirt: data.shirt.max(0),
        pants: data.pants.max(0),
        tshirt: data.tshirt.max(0),
        tool: data.tool.max(0),
        hat1: data.hat1.max(0),
        hat2: data.hat2.max(0),
        hat3: data.hat3.max(0),
        hat4: data.hat4.max(0),
        hat5: data.hat5.max(0),
    }
}

fn local_bundle() -> (crate::common::net::auth::ValidateResponse, AvatarAppearance) {
    (
        crate::common::net::auth::ValidateResponse {
            uid: 1,
            username: "LocalPlayer".to_string(),
        },
        AvatarAppearance::for_uid(1),
    )
}

pub fn fetch_bundle(
    ukey: &str,
    allow_unauthenticated: bool,
) -> Result<(crate::common::net::auth::ValidateResponse, AvatarAppearance), String> {
    fetch_bundle_with_trusted(
        ukey,
        allow_unauthenticated,
        &crate::common::net::auth::PlaytestIdentity::default(),
    )
}

pub fn fetch_bundle_with_trusted(
    ukey: &str,
    allow_unauthenticated: bool,
    trusted: &crate::common::net::auth::PlaytestIdentity,
) -> Result<(crate::common::net::auth::ValidateResponse, AvatarAppearance), String> {
    if allow_unauthenticated {
        if trusted.matches(ukey) {
            return Ok(fetch_playtest_bundle(
                trusted,
                &crate::common::net::api::api_base(),
            ));
        }
        if ukey == "studio_play_local_key" || ukey.starts_with("offline_") {
            return Ok(local_bundle());
        }
    }
    match fetch_remote(ukey) {
        Ok(bundle) => Ok(bundle),
        Err(e) => {
            if allow_unauthenticated {
                return Ok(local_bundle());
            }
            Err(e)
        }
    }
}

fn fetch_playtest_bundle(
    trusted: &crate::common::net::auth::PlaytestIdentity,
    base: &str,
) -> (crate::common::net::auth::ValidateResponse, AvatarAppearance) {
    let (identity, default_avatar) = trusted.bundle();
    let avatar = fetch_avatar_data(base, identity.uid).unwrap_or_else(|error| {
        warn!("Studio playtest avatar for user {}: {error}", identity.uid);
        default_avatar
    });
    (identity, avatar)
}

fn fetch_avatar_data(base: &str, uid: i32) -> Result<AvatarAppearance, String> {
    let response = crate::common::net::api::shared_auth_client()?
        .get(format!("{base}/api/v1/avatar/data/{uid}"))
        .send()
        .and_then(reqwest::blocking::Response::error_for_status)
        .map_err(|error| error.to_string())?;
    let data = response.json().map_err(|error| error.to_string())?;
    Ok(from_json(uid, data))
}

fn fetch_remote(
    ukey: &str,
) -> Result<(crate::common::net::auth::ValidateResponse, AvatarAppearance), String> {
    let base = crate::common::net::api::api_base();
    let api_key = crate::common::net::api::gameserver_api_key()?;
    let url = format!("{base}/api/v1/gameserver/avatar");
    let client = crate::common::net::api::shared_auth_client()?;
    let resp = client
        .get(&url)
        .query(&[("ukey", ukey)])
        .header("X-Gameserver-Key", api_key)
        .send()
        .map_err(|e| format!("avatar bundle request failed: {e}"))?;
    let status = resp.status();
    let body = resp
        .text()
        .map_err(|e| format!("failed to read avatar bundle response: {e}"))?;
    if !status.is_success() {
        return Err(format!("avatar server returned error: {status}: {body}"));
    }
    let bundle: AvatarBundleJson =
        serde_json::from_str(&body).map_err(|e| format!("invalid avatar bundle: {e}"))?;
    let validate = crate::common::net::auth::ValidateResponse {
        uid: bundle.uid,
        username: bundle.username,
    };
    Ok((validate, from_json(bundle.uid, bundle.avatar)))
}

pub struct AssetUrl {
    pub key: String,
    pub url: String,
}

pub fn asset_url(key: &str) -> Option<AssetUrl> {
    let parsed = parse_key(key)?;
    Some(AssetUrl {
        key: parsed.to_string(),
        url: parsed.url(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    #[test]
    fn invalid_unicode_color_uses_fallback() {
        let fallback = [0.1, 0.2, 0.3];
        assert_eq!(
            AvatarAppearance::hex_to_color("aéabc", fallback),
            Color::srgb(0.1, 0.2, 0.3)
        );
    }

    #[test]
    fn normalizes_shop_types_like_website() {
        assert_eq!(shop_kind("Hats"), "hat");
        assert_eq!(shop_kind("faces"), "faces");
        assert_eq!(shop_kind("Shirt"), "shirts");
        assert_eq!(shop_kind("TSHIRT"), "tshirts");
        assert_eq!(shop_kind("Pants"), "pants");
        assert_eq!(shop_kind("gear"), "gear");
    }

    #[test]
    fn asset_keys_round_trip() {
        let key = texture_key("shirts", 12);
        let Some(parsed) = parse_key(&key) else {
            panic!("shirt key should parse");
        };
        assert_eq!(parsed.kind, AssetKind::Texture);
        assert_eq!(parsed.item, ShopItem::Shirt);
        assert_eq!(parsed.id, 12);
        let mesh = mesh_key("HAT", 5);
        let Some(parsed) = parse_key(&mesh) else {
            panic!("hat mesh key should parse");
        };
        assert_eq!(parsed.item, ShopItem::Hat);
        assert!(parse_key("texture:shirts:0").is_none());
        assert!(parse_key("mesh:faces:3").is_none());
        assert!(parse_key("texture:unknown:3").is_none());
        assert!(parse_key("texture:faces:3:extra").is_none());
        assert!(parse_key("bogus").is_none());
    }

    #[test]
    fn default_avatar_has_website_defaults() {
        let person = AvatarAppearance::for_uid(7);
        assert_eq!(person.uid, 7);
        assert_eq!(person.head_color, DEFAULT_HEAD_COLOR);
        assert_eq!(person.torso_color, DEFAULT_TORSO_COLOR);
        assert_eq!(person.face, 0);
        assert!(person.needed_keys().is_empty());
    }

    #[test]
    fn required_keys_mirror_renderer() {
        let mut person = AvatarAppearance::default();
        person.face = 3;
        person.shirt = 10;
        person.pants = 11;
        person.tshirt = 12;
        person.hat1 = 5;
        person.hat2 = 6;
        let keys = person.needed_keys();
        assert!(keys.contains(&texture_key("faces", 3)));
        assert!(keys.contains(&texture_key("shirts", 10)));
        assert!(keys.contains(&texture_key("pants", 11)));
        assert!(keys.contains(&texture_key("tshirts", 12)));
        assert!(keys.contains(&mesh_key("hat", 5)));
        assert!(keys.contains(&texture_key("hat", 5)));
        assert!(keys.contains(&mesh_key("hat", 6)));
        assert_eq!(keys.len(), 8);
    }

    #[test]
    fn tool_keys_mirror_gear_assets() {
        let mut person = AvatarAppearance::default();
        person.tool = 1007;
        let keys = person.needed_keys();
        assert!(keys.contains(&mesh_key("gear", 1007)));
        assert!(keys.contains(&texture_key("gear", 1007)));
        assert_eq!(keys.len(), 2);
        assert_eq!(AvatarAppearance::default().tool, 0);
    }

    #[test]
    fn parses_tool_from_gameserver_bundle() {
        let data: AvatarJson =
            serde_json::from_str(r#"{"hat1": 4, "tool": 1007, "tshirt": -3}"#).unwrap();
        let person = from_json(9, data);
        assert_eq!(person.tool, 1007);
        assert_eq!(person.hat1, 4);
        assert_eq!(person.tshirt, 0);
        assert_eq!(person.uid, 9);
    }

    #[test]
    fn parses_hex_colors() {
        let color = AvatarAppearance::hex_to_color("#ff0000", [0.0, 0.0, 0.0]);
        let srgba = color.to_srgba();
        assert!((srgba.red - 1.0).abs() < 0.01);
        assert!(srgba.green < 0.01);
        let fallback = AvatarAppearance::hex_to_color("zzz", [0.1, 0.2, 0.3]);
        let srgba = fallback.to_srgba();
        assert!((srgba.red - 0.1).abs() < 0.05);
    }

    #[test]
    fn offline_bundle_short_circuits() {
        let Ok((who, person)) = fetch_bundle("offline_test", true) else {
            panic!("offline bundle should succeed");
        };
        assert_eq!(who.username, "LocalPlayer");
        assert_eq!(person.uid, 1);
    }

    #[test]
    fn dev_fallback_never_kicks() {
        let Ok((who, person)) = fetch_bundle("some_random_client_ukey", true) else {
            panic!("dev fallback should succeed");
        };
        assert_eq!(who.username, "LocalPlayer");
        assert_eq!(person.uid, 1);
    }

    fn playtest_bundle_from_response(
        status: &'static str,
        body: &'static str,
    ) -> (crate::common::net::auth::ValidateResponse, AvatarAppearance) {
        let trusted = crate::common::net::auth::PlaytestIdentity {
            ukey: "real_studio_ukey".to_string(),
            uid: 42,
            username: "RealUser".to_string(),
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut lines = BufReader::new(&stream).lines();
            assert_eq!(
                lines.next().unwrap().unwrap(),
                "GET /api/v1/avatar/data/42 HTTP/1.1"
            );
            for line in lines {
                let line = line.unwrap();
                if line.is_empty() {
                    break;
                }
                assert!(!line.to_ascii_lowercase().starts_with("x-gameserver-key:"));
            }
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len(),
            )
            .unwrap();
        });
        let bundle = fetch_playtest_bundle(&trusted, &base);
        server.join().unwrap();
        bundle
    }

    #[test]
    fn trusted_playtest_loads_signed_in_avatar() {
        let (who, person) = playtest_bundle_from_response(
            "200 OK",
            r##"{"head_color":"#123456","face_id":7,"shirt":12,"hat1":3,"tool":18}"##,
        );
        assert_eq!(who.uid, 42);
        assert_eq!(who.username, "RealUser");
        assert_eq!(person.uid, 42);
        assert_eq!(person.head_color, "123456");
        assert_eq!(person.face, 7);
        assert_eq!(person.shirt, 12);
        assert_eq!(person.hat1, 3);
        assert_eq!(person.tool, 18);
    }

    #[test]
    fn trusted_playtest_identity_survives_backend_outage() {
        let (who, person) = playtest_bundle_from_response("503 Service Unavailable", "{}");
        assert_eq!(who.uid, 42);
        assert_eq!(who.username, "RealUser");
        assert_eq!(person, AvatarAppearance::for_uid(42));
    }

    #[test]
    fn trusted_playtest_identity_ignores_other_ukeys() {
        let trusted = crate::common::net::auth::PlaytestIdentity {
            ukey: "real_studio_ukey".to_string(),
            uid: 42,
            username: "RealUser".to_string(),
        };
        let Ok((who, _)) = fetch_bundle_with_trusted("someone_else", true, &trusted) else {
            panic!("untrusted ukey should still resolve in studio mode");
        };
        assert_eq!(who.username, "LocalPlayer");
    }

    #[test]
    fn asset_urls_point_at_public_shop_uploads() {
        let base = crate::common::net::api::API_BASE_URL;
        let texture = parse_key("texture:face:3").unwrap();
        assert_eq!(texture.to_string(), "texture:faces:3");
        assert_eq!(
            texture.url_at(base),
            format!("{base}/assets/uploads/shop/faces/3.png")
        );
        let mesh = parse_key("mesh:hats:1001").unwrap();
        assert_eq!(mesh.to_string(), "mesh:hat:1001");
        assert_eq!(
            mesh.url_at(base),
            format!("{base}/assets/uploads/shop/hat/1001.obj")
        );
        let local = parse_key("texture:tool:1007").unwrap();
        assert_eq!(
            local.url_at("http://127.0.0.1:3000"),
            "http://127.0.0.1:3000/assets/uploads/shop/gear/1007.png"
        );
    }
}
