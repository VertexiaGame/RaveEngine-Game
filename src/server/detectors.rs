use crate::common::game::detectors::DetectorInput;
use crate::scripting::plugin::detectors::PointerState;
use crate::server::ClientPlayerMap;
use avian3d::prelude::SpatialQuery;
use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use lightyear::prelude::*;
use std::collections::HashMap;

pub(crate) fn receive_detector_input(
    world: &mut World,
    mut pointers: Local<HashMap<Entity, PointerState>>,
    mut spatial: Local<Option<SystemState<SpatialQuery>>>,
) {
    let mut receivers =
        world.query_filtered::<(&RemoteId, &mut MessageReceiver<DetectorInput>), With<Connected>>();
    let mut inputs = Vec::new();
    for (remote, mut receiver) in receivers.iter_mut(world) {
        inputs.extend(
            receiver
                .receive()
                .map(|input| (remote.0.to_bits(), input)),
        );
    }
    for (remote, input) in inputs {
        if let Some(&player) = world.resource::<ClientPlayerMap>().0.get(&remote) {
            pointers
                .entry(player)
                .or_default()
                .input(world, &mut spatial, player, input, true);
        }
    }
    pointers.retain(|&player, pointer| {
        pointer.maintain(world, player);
        pointer.is_active()
    });
}
