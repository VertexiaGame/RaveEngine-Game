use bevy::prelude::*;

#[derive(Resource)]
pub struct ClientUkey(pub String);

#[derive(Resource)]
pub struct LocalClientId(pub u64);

#[derive(Component)]
pub struct LocalPlayer;

#[derive(Component)]
pub struct UniqueLocalMaterial;

#[derive(Component)]
pub(crate) struct ClientPhysicsInitializer;

#[derive(Component)]
pub struct StartupCamera;

#[derive(Component)]
pub struct NeedsCharacterVisuals;

#[derive(Component)]
pub struct CharacterVisualsSpawned;

#[derive(Component)]
pub struct PlayerVisualChild {
    pub parent: Entity,
}

#[derive(Component)]
pub struct HelloSent;

#[derive(Component, Clone, Copy, Default)]
pub(crate) struct LocalInterpState {
    pub(crate) prev: Transform,
    pub(crate) curr: Transform,
    pub(crate) initialized: bool,
    pub(crate) teleport_epoch: u32, // last teleport applied to the local player
}
