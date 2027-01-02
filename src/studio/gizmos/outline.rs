use super::sync::selection_bounds;
use crate::common::game::assets::{IMAGE_CORNERS, components::Image};
use crate::common::game::bricks::components::Brick;
use crate::common::game::tools::Tool;
use crate::studio::tools::Selection;
use bevy::prelude::*;
fn draw_outline_recursive(
    entity: Entity,
    bricks: &Query<
        (
            &GlobalTransform,
            Option<&crate::common::game::bricks::components::BrickShapeComponent>,
            Option<&Children>,
        ),
        With<Brick>,
    >,
    gizmos: &mut Gizmos,
) {
    if let Ok((global_transform, shape_opt, children_opt)) = bricks.get(entity) {
        let (scale, rotation, translation) = global_transform.to_scale_rotation_translation();
        let shape = shape_opt
            .map(|s| s.shape)
            .unwrap_or(crate::common::game::bricks::components::BrickShape::Block);
        match shape {
            crate::common::game::bricks::components::BrickShape::Block
            | crate::common::game::bricks::components::BrickShape::Wedge
            | crate::common::game::bricks::components::BrickShape::CornerWedge => {
                let outline_scale = scale * shape.base_size_studs() * 0.28;
                let outline_transform = Transform {
                    translation,
                    rotation,
                    scale: outline_scale,
                };
                gizmos.cube(outline_transform, Color::srgb(1.0, 1.0, 1.0));
            }
            crate::common::game::bricks::components::BrickShape::Cylinder => {
                let outline_scale = scale * shape.base_size_studs() * 0.28;
                let outline_transform = Transform {
                    translation,
                    rotation,
                    scale: outline_scale,
                };
                gizmos.cube(outline_transform, Color::srgb(1.0, 1.0, 1.0));
            }
            crate::common::game::bricks::components::BrickShape::Sphere => {
                let base_radius = 1.0 * 0.28;
                let half_size_xy = Vec2::new(scale.x * base_radius, scale.y * base_radius);
                let isometry_xy = Isometry3d::new(translation, rotation);
                gizmos.ellipse(isometry_xy, half_size_xy, Color::srgb(1.0, 1.0, 1.0));
                let half_size_yz = Vec2::new(scale.z * base_radius, scale.y * base_radius);
                let isometry_yz = Isometry3d::new(
                    translation,
                    rotation * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
                );
                gizmos.ellipse(isometry_yz, half_size_yz, Color::srgb(1.0, 1.0, 1.0));
                let half_size_xz = Vec2::new(scale.x * base_radius, scale.z * base_radius);
                let isometry_xz = Isometry3d::new(
                    translation,
                    rotation * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
                );
                gizmos.ellipse(isometry_xz, half_size_xz, Color::srgb(1.0, 1.0, 1.0));
            }
        }
        if let Some(children) = children_opt {
            for child in children.iter() {
                draw_outline_recursive(child, bricks, gizmos);
            }
        }
    }
}
pub fn draw_selection_outline(
    selection: Res<Selection>,
    physics_state: Res<crate::common::game::physics::PhysicsSimulationState>,
    playtest: Option<Res<crate::client::PlaytestState>>,
    bricks: Query<
        (
            &GlobalTransform,
            Option<&crate::common::game::bricks::components::BrickShapeComponent>,
            Option<&Children>,
        ),
        With<Brick>,
    >,
    tools: Query<&Children, With<Tool>>,
    images: Query<
        (&GlobalTransform, &InheritedVisibility),
        (With<Image>, Without<crate::scripting::ecs::DetachedInstance>),
    >,
    sounds: Query<
        (&GlobalTransform, &crate::common::game::assets::components::Sound),
        (
            With<crate::common::game::assets::components::Sound>,
            Without<Brick>,
        ),
    >,
    bounds_query: Query<
        (
            &GlobalTransform,
            Option<&crate::common::game::bricks::components::BrickShapeComponent>,
        ),
        With<Brick>,
    >,
    show_audio: Res<crate::studio::sound_icons::StudioShowAudio>,
    mut gizmos: Gizmos,
) {
    if *physics_state == crate::common::game::physics::PhysicsSimulationState::Running {
        return;
    }
    let playtesting_active = playtest.map_or(false, |p| p.active);
    if playtesting_active {
        return;
    }
    for &selected_entity in &selection.entities {
        if let Ok(children) = tools.get(selected_entity) {
            for child in children.iter() {
                draw_outline_recursive(child, &bricks, &mut gizmos);
            }
        } else {
            draw_outline_recursive(selected_entity, &bricks, &mut gizmos);
        }
        if let Ok((global, visibility)) = images.get(selected_entity)
            && visibility.get()
        {
            let corners = IMAGE_CORNERS.map(|corner| global.transform_point(corner));
            gizmos.linestrip(corners.into_iter().chain([corners[0]]), Color::WHITE);
        }
        if let Ok((sound_global, sound)) = sounds.get(selected_entity) {
            if !sound.spatial {
                continue;
            }
            if !show_audio.enabled {
                continue;
            }
            let (_, rotation, translation) = sound_global.to_scale_rotation_translation();
            let scale = sound_global.scale()
                * Vec3::new(
                    crate::studio::sound_icons::SOUND_ICON_SCALE,
                    crate::studio::sound_icons::SOUND_ICON_SCALE,
                    0.1,
                )
                .max(Vec3::splat(0.1));
            let outline_transform = Transform {
                translation,
                rotation,
                scale,
            };
            gizmos.cube(outline_transform, Color::srgb(1.0, 1.0, 1.0));
        }
    }
    if selection.entities.len() > 1 {
        if let Some((min, max)) = selection_bounds(&selection.entities, &bounds_query) {
            let size = max - min;
            if size.length_squared() > 1.0e-6 {
                let transform = Transform {
                    translation: (min + max) * 0.5,
                    rotation: Quat::IDENTITY,
                    scale: size,
                };
                gizmos.cube(transform, Color::srgb(0.20, 0.55, 1.0));
            }
        }
    }
}
