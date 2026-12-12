use crate::common::net::avatar::AvatarAppearance;
use crate::common::net::messages::ToggleToolRequest;
use crate::common::net::player_life::PlayerLife;
use crate::common::net::tool_loadout::ToolLoadout;
use crate::server::ClientPlayerMap;
use bevy::prelude::*;
use lightyear::prelude::*;

pub(crate) fn handle_tool_toggles(
    mut receivers: Query<(&RemoteId, &mut MessageReceiver<ToggleToolRequest>), With<Connected>>,
    map: Res<ClientPlayerMap>,
    mut players: Query<(&PlayerLife, &mut ToolLoadout, &mut AvatarAppearance)>,
) {
    for (remote, mut receiver) in &mut receivers {
        let player = map.0.get(&remote.0.to_bits()).copied();
        for request in receiver.receive() {
            if let Some(player) = player
                && let Ok((life, mut loadout, mut avatar)) = players.get_mut(player)
                && life.accepts_input(request.generation)
                && let Some(tool) = loadout.bypass_change_detection().toggle_slot(request.slot)
            {
                loadout.set_changed();
                avatar.tool = tool;
            }
        }
    }
}
