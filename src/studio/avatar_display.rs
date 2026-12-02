use bevy::prelude::*;
use bevy_egui::egui;
use crossbeam_channel::{Receiver, Sender, unbounded};
use std::time::Duration;

use crate::client::{PlaytestState, is_playtesting};
use crate::client::ui::chat_container::LocalUsername;
use crate::common::net::api::{api_base, blocking_client};
use crate::studio::auth::StudioAuthStore;

#[derive(Resource, Default)]
pub struct AvatarUi {
    pub uid: Option<i32>,
    pub username: String,
    pub image_handle: Option<Handle<Image>>,
    pub avatar_tex_id: Option<egui::TextureId>,
    pub fetching_uid: Option<i32>,
    rx: Option<Receiver<(i32, Vec<u8>)>>,
}

fn shot_url(uid: i32) -> String {
    format!("{}/avatar/headshot/{}", api_base(), uid)
}

fn fetch_shot(uid: i32) -> Option<Vec<u8>> {
    let client = blocking_client(Duration::from_secs(10)).ok()?;
    let resp = client.get(&shot_url(uid)).send().ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let bytes = resp.bytes().ok()?.to_vec();
    if bytes.is_empty() || bytes.len() >= (4 << 20) {
        return None;
    }
    Some(bytes)
}

pub fn poll_auth(auth_store: Res<StudioAuthStore>, mut ui: ResMut<AvatarUi>) {
    let login = auth_store.credentials.clone();
    let Some(person) = login else {
        clear_ui(&mut ui);
        return;
    };
    if person.ukey.is_empty() {
        clear_ui(&mut ui);
        return;
    }
    if ui.uid == Some(person.uid) && ui.username == person.username {
        return;
    }
    ui.uid = Some(person.uid);
    ui.username = person.username.clone();
    ui.image_handle = None;
    ui.avatar_tex_id = None;
    if ui.fetching_uid == Some(person.uid) {
        return;
    }
    ui.fetching_uid = Some(person.uid);
    let (tx, rx): (Sender<(i32, Vec<u8>)>, Receiver<(i32, Vec<u8>)>) = unbounded();
    ui.rx = Some(rx);
    let uid = person.uid;
    std::thread::spawn(move || {
        if let Some(data) = fetch_shot(uid) {
            let _ = tx.send((uid, data));
        }
    });
}

fn clear_ui(ui: &mut AvatarUi) {
    if ui.uid.is_some() || !ui.username.is_empty() || ui.image_handle.is_some() {
        ui.uid = None;
        ui.username.clear();
        ui.image_handle = None;
        ui.avatar_tex_id = None;
        ui.fetching_uid = None;
        ui.rx = None;
    }
}

pub fn apply_image(mut ui: ResMut<AvatarUi>, mut images: ResMut<Assets<Image>>) {
    let Some(rx) = ui.rx.clone() else {
        return;
    };
    let mut done = false;
    for (uid, bytes) in rx.try_iter() {
        if Some(uid) != ui.uid {
            continue;
        }
        if let Some(img) = crate::client::avatar::image::decode_ui_image(&bytes) {
            ui.image_handle = Some(images.add(img));
            ui.avatar_tex_id = None;
        }
        done = true;
    }
    if done {
        ui.fetching_uid = None;
    }
}

pub fn sync_name(
    auth_store: Res<StudioAuthStore>,
    playtest: Option<Res<PlaytestState>>,
    mut local: ResMut<LocalUsername>,
) {
    if !is_playtesting(playtest) {
        return;
    }
    if let Some(person) = auth_store.credentials.as_ref() {
        if !person.username.is_empty() && local.0 != person.username {
            local.0 = person.username.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shot_url_uses_avatar_route() {
        let prev = std::env::var("VERTIGO_API_DOMAIN").ok();
        unsafe {
            std::env::remove_var("VERTIGO_API_DOMAIN");
        }
        let url = shot_url(42);
        assert!(url.ends_with("/avatar/headshot/42"));
        if let Some(value) = prev {
            unsafe {
                std::env::set_var("VERTIGO_API_DOMAIN", value);
            }
        }
    }

    #[test]
    fn clears_on_logout() {
        let mut app = App::new();
        app.init_resource::<StudioAuthStore>();
        app.init_resource::<AvatarUi>();
        app.add_systems(Update, poll_auth);
        app.update();
        let ui = app.world().resource::<AvatarUi>();
        assert!(ui.uid.is_none());
        assert!(ui.username.is_empty());
    }

    #[test]
    fn playtest_username_overrides_local_name() {
        let mut app = App::new();
        app.init_resource::<PlaytestState>();
        app.init_resource::<LocalUsername>();
        app.init_resource::<StudioAuthStore>();
        app.world_mut().resource_mut::<PlaytestState>().active = true;
        app.world_mut()
            .resource_mut::<LocalUsername>()
            .0 = "LocalPlayer".to_string();
        let mut auth = app.world_mut().resource_mut::<StudioAuthStore>();
        auth.credentials = Some(crate::studio::auth::StoredCredentials {
            username: "RealUser".to_string(),
            uid: 9,
            ukey: "secret".to_string(),
        });
        app.add_systems(Update, sync_name);
        app.update();
        let name = app.world().resource::<LocalUsername>();
        assert_eq!(name.0, "RealUser");
    }
}
