use bevy::prelude::*;
use lightyear::prelude::*;

use crate::common::net::avatar::parse_key;
use crate::common::net::messages::{AvatarAssetRequest, AvatarAssetUrl, GameChannel};

pub fn handle_requests(
    mut clients: Query<
        (
            &mut MessageReceiver<AvatarAssetRequest>,
            &mut MessageSender<AvatarAssetUrl>,
        ),
        With<RemoteId>,
    >,
) {
    for (mut inbox, mut sender) in &mut clients {
        for req in inbox.receive() {
            let Some(key) = parse_key(&req.key) else {
                continue;
            };
            sender.send::<GameChannel>(AvatarAssetUrl {
                key: key.to_string(),
                url: key.url(),
            });
        }
    }
}
