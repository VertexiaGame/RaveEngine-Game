use super::interpolation::*;
use super::prediction::*;
use super::state::*;
use bevy::prelude::*;
use lightyear::prelude::*;

#[cfg(feature = "bench")]
pub(crate) fn spawn_client_benchmark(mut commands: Commands) {
    use avian3d::prelude::*;

    commands.spawn((
        Transform::from_xyz(0.0, -0.14, 0.0),
        RigidBody::Static,
        Collider::cuboid(120.0, 0.28, 120.0),
        CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF),
    ));
    for index in 0..100u64 {
        let x = (index % 10) as f32 * 2.0;
        let z = (index / 10) as f32 * 2.0;
        let player = crate::common::net::components::Player {
            client_id: index,
            username: format!("BenchPlayer{index}"),
            ..default()
        };
        let transform = Transform::from_xyz(x, 0.84, z);
        commands.spawn((player.clone(), transform, Visibility::Inherited));
        commands.spawn((player.clone(), transform, Predicted));
        commands.spawn((player, transform, Interpolated));
    }
}

#[cfg(feature = "bench")]
pub fn add_client_benchmark(app: &mut App) {
    app.add_systems(Startup, spawn_client_benchmark)
        .add_systems(
            Update,
            (
                sync_predicted_interpolated_transforms,
                hide_confirmed_player_visuals,
            )
                .chain(),
        );
}
