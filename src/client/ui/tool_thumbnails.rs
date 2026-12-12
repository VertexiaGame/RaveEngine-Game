use crate::client::avatar::image::decode_ui_image;
use crate::common::net::api::{api_base, blocking_client};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiTextureHandle, egui};
use crossbeam_channel::{Receiver, TryRecvError, bounded};
use std::collections::HashMap;
use std::io::Read;
use std::time::{Duration, Instant};

const MAX_THUMBNAIL_BYTES: usize = 4 << 20;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const RETRY_DELAY: Duration = Duration::from_secs(30);

enum Thumbnail {
    Fetching(Receiver<Option<Image>>),
    Ready(egui::TextureId),
    RetryAt(Instant),
}

#[derive(Default)]
pub(super) struct ToolThumbnails(HashMap<i32, Thumbnail>);

impl ToolThumbnails {
    pub fn texture(
        &mut self,
        id: i32,
        contexts: &mut EguiContexts,
        images: &mut Assets<Image>,
    ) -> Option<egui::TextureId> {
        let thumbnail = self.0.entry(id).or_insert_with(|| request(id));
        match thumbnail {
            Thumbnail::Fetching(rx) => match rx.try_recv() {
                Ok(Some(image)) => {
                    let texture = contexts.add_image(EguiTextureHandle::Strong(images.add(image)));
                    *thumbnail = Thumbnail::Ready(texture);
                    Some(texture)
                }
                Ok(None) | Err(TryRecvError::Disconnected) => {
                    *thumbnail = Thumbnail::RetryAt(Instant::now() + RETRY_DELAY);
                    None
                }
                Err(TryRecvError::Empty) => None,
            },
            Thumbnail::Ready(texture) => Some(*texture),
            Thumbnail::RetryAt(at) => {
                if Instant::now() >= *at {
                    *thumbnail = request(id);
                }
                None
            }
        }
    }
}

fn request(id: i32) -> Thumbnail {
    let (tx, rx) = bounded(1);
    let _ = std::thread::Builder::new()
        .name("tool-thumbnail".into())
        .spawn(move || {
            let _ = tx.send(fetch(&api_base(), id));
        });
    Thumbnail::Fetching(rx)
}

fn fetch(base: &str, id: i32) -> Option<Image> {
    let response = blocking_client(REQUEST_TIMEOUT)
        .ok()?
        .get(format!("{base}/api/v1/avatar/shop/gear/{id}.png"))
        .send()
        .ok()?
        .error_for_status()
        .ok()?;
    let mut bytes = Vec::new();
    response
        .take(MAX_THUMBNAIL_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > MAX_THUMBNAIL_BYTES {
        return None;
    }
    decode_ui_image(&bytes)
}
