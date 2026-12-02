use bevy::prelude::*;
use lightyear::prelude::*;

use crate::common::net::avatar::asset_url;

pub fn handle_requests(
    mut clients: Query<(
        Entity,
        &RemoteId,
        &mut MessageReceiver<crate::common::net::messages::AvatarAssetRequest>,
        &mut MessageSender<crate::common::net::messages::AvatarAssetUrl>,
    )>,
) {
    for (_, _remote_id, mut inbox, mut sender) in clients.iter_mut() {
        for req in inbox.receive() {
            let Some(resolved) = asset_url(req.key.trim()) else {
                continue;
            };
            let _ = sender.send::<crate::common::net::messages::GameChannel>(
                crate::common::net::messages::AvatarAssetUrl {
                    key: resolved.key,
                    url: resolved.url,
                },
            );
        }
    }
}
