use crate::client::PlaytestState;
use crate::client::player::animation::{
    AVATAR_STUD_SCALE, AvatarLimbKind, left_hand_grip, raised_left_arm,
};
use crate::client::player::loader::AvatarBodyAssets;
use crate::common::game::tools::{Tool, inverse_pose};
use crate::studio::tools::{OnboardingState, Selection};
use crate::studio::ui::tool_objects::ToolScene;
use bevy::camera::visibility::RenderLayers;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::transform::helper::TransformHelper;

pub(crate) struct ToolPreview {
    tool: Entity,
    dummy: Entity,
}

pub(crate) fn sync_tool_preview(
    mut commands: Commands,
    scene: ToolScene,
    selection: Res<Selection>,
    onboarding: Res<State<OnboardingState>>,
    playtest: Option<Res<PlaytestState>>,
    assets: Option<Res<AvatarBodyAssets>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    mut dummy_material: Local<Option<Handle<StandardMaterial>>>,
    poses: TransformHelper,
    transforms: Query<&Transform>,
    mut tool_visibility: Query<&mut Visibility, With<Tool>>,
    mut preview: Local<Option<ToolPreview>>,
) {
    let editing = *onboarding.get() == OnboardingState::Inactive
        && playtest.is_none_or(|playtest| !playtest.active);
    let selected = if editing {
        scene.selected_tools(&selection)
    } else {
        Vec::new()
    };
    for (entity, _) in scene.tools() {
        if let Ok(mut visibility) = tool_visibility.get_mut(entity) {
            visibility.set_if_neq(if selected.contains(&entity) {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }

    let target = selected.first().and_then(|&entity| {
        let pose = poses
            .compute_global_transform(entity)
            .ok()?
            .compute_transform();
        (pose.translation.is_finite() && pose.rotation.is_finite()).then_some((entity, pose))
    });

    if preview
        .as_ref()
        .is_some_and(|preview| target.is_none_or(|(tool, _)| preview.tool != tool))
        && let Some(previous) = preview.take()
    {
        commands.entity(previous.dummy).try_despawn();
    }

    let (Some((tool, pose)), Some(assets), Some(mut materials)) = (target, assets, materials)
    else {
        return;
    };
    let material = dummy_material.get_or_insert_with(|| {
        materials.add(StandardMaterial {
            base_color: Color::srgba(0.42, 0.67, 0.78, 0.30),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        })
    });
    let dummy_pose = hand_preview_pose(pose);
    if let Some(preview) = preview.as_ref() {
        if transforms
            .get(preview.dummy)
            .is_ok_and(|previous| *previous != dummy_pose)
        {
            commands.entity(preview.dummy).try_insert(dummy_pose);
        }
    } else {
        let dummy = spawn_dummy(&mut commands, dummy_pose, &assets, material);
        *preview = Some(ToolPreview { tool, dummy });
    }
}

fn hand_frame() -> Transform {
    raised_left_arm().mul_transform(left_hand_grip())
}

fn hand_preview_pose(reference: Transform) -> Transform {
    let grip_frame =
        Transform::from_scale(Vec3::splat(AVATAR_STUD_SCALE)).mul_transform(hand_frame());
    Transform::from_translation(reference.translation)
        .with_rotation(reference.rotation)
        .mul_transform(inverse_pose(grip_frame))
        .with_scale(Vec3::splat(AVATAR_STUD_SCALE))
}

fn spawn_dummy(
    commands: &mut Commands,
    pose: Transform,
    assets: &AvatarBodyAssets,
    material: &Handle<StandardMaterial>,
) -> Entity {
    let root = commands.spawn((pose, Visibility::Inherited)).id();
    for part in &assets.parts {
        let transform = match part.name {
            "TShirt" => continue,
            name if name == AvatarLimbKind::LeftArm.part_name() => raised_left_arm().mul_transform(
                Transform::from_translation(-AvatarLimbKind::LeftArm.pivot()),
            ),
            _ => Transform::IDENTITY,
        };
        commands.spawn((
            Mesh3d(part.mesh.clone()),
            MeshMaterial3d(material.clone()),
            RenderLayers::layer(1),
            transform,
            ChildOf(root),
            Pickable::IGNORE,
            NotShadowCaster,
        ));
    }
    root
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dummy_hand_uses_the_tool_orientation() {
        for tool in [
            Transform::IDENTITY,
            Transform::from_xyz(3.0, 0.5, 4.0)
                .with_rotation(Quat::from_rotation_x(0.5))
                .with_scale(Vec3::new(0.7, 2.0, 1.0)),
        ] {
            let attachment = hand_preview_pose(tool).mul_transform(hand_frame());
            assert!(attachment.translation.abs_diff_eq(tool.translation, 1e-5));
            assert!((attachment.rotation * Vec3::X).abs_diff_eq(tool.rotation * Vec3::X, 1e-5));
            assert!(attachment.scale.abs_diff_eq(Vec3::ONE, 1e-5));
        }
    }

    #[test]
    fn preview_stays_fixed_and_matches_the_equipped_pose_after_reselection() {
        use crate::client::player::loader::AvatarBodyPart;
        use crate::common::game::bricks::components::Brick;
        use crate::common::game::tools::capture_held_tool;
        let mut app = App::new();
        app.add_systems(Update, sync_tool_preview)
            .insert_resource(State::new(OnboardingState::Inactive))
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(AvatarBodyAssets {
                parts: vec![AvatarBodyPart {
                    name: "LeftArm",
                    mesh: Handle::default(),
                    material: Handle::default(),
                }],
            });
        let world = app.world_mut();
        let tool = world.spawn((Tool::default(), Name::new("Tool"))).id();
        let other = world.spawn((Tool::default(), Name::new("Other tool"))).id();
        let initial = Transform::from_xyz(0.0, 0.3, 0.8);
        let handle = world
            .spawn((Name::new("Handle"), initial, ChildOf(tool), Brick))
            .id();
        let body = world
            .spawn((
                Name::new("Part"),
                Transform::IDENTITY,
                ChildOf(tool),
                Brick,
                Mesh3d::default(),
            ))
            .id();
        world.insert_resource(Selection {
            entity: Some(handle),
            ..default()
        });
        app.update();
        let world = app.world_mut();
        assert_eq!(world.get::<Visibility>(tool), Some(&Visibility::Inherited));
        assert_eq!(world.get::<Visibility>(other), Some(&Visibility::Hidden));
        let root = world
            .query_filtered::<&ChildOf, With<MeshMaterial3d<StandardMaterial>>>()
            .single(world)
            .unwrap()
            .parent();
        assert_eq!(world.query::<&Mesh3d>().iter(world).count(), 2);
        assert_eq!(
            *world.get::<Transform>(root).unwrap(),
            hand_preview_pose(Transform::IDENTITY)
        );

        let moved = Transform::from_xyz(0.5, 1.4, 0.0).with_rotation(Quat::from_rotation_y(0.5));
        world.entity_mut(handle).insert(moved);
        app.update();
        let dummy_pose = hand_preview_pose(Transform::IDENTITY);
        assert_eq!(*app.world().get::<Transform>(root).unwrap(), dummy_pose,);
        assert_eq!(
            *app.world().get::<Transform>(body).unwrap(),
            Transform::IDENTITY
        );
        let world = app.world_mut();
        let script = world
            .spawn((
                crate::scripting::ecs::ServerScript::default(),
                ChildOf(tool),
            ))
            .id();
        world
            .resource_mut::<Selection>()
            .replace_entities(vec![script]);
        app.update();
        assert!(app.world().get_entity(root).is_err());
        assert_eq!(
            app.world().get::<Visibility>(tool),
            Some(&Visibility::Hidden)
        );
        app.world_mut().insert_resource(Selection {
            entity: Some(handle),
            ..default()
        });
        app.update();
        let world = app.world_mut();
        let root = world
            .query_filtered::<&ChildOf, With<MeshMaterial3d<StandardMaterial>>>()
            .single(world)
            .unwrap()
            .parent();
        assert_eq!(*world.get::<Transform>(root).unwrap(), dummy_pose);

        let held = capture_held_tool(world, tool).unwrap();
        let equipped = dummy_pose
            .mul_transform(hand_frame())
            .mul_transform(held.bricks[0].transform);
        let head = dummy_pose.transform_point(AvatarLimbKind::Head.pivot());
        assert!(equipped.translation.y > head.y);
        assert!(equipped.translation.abs_diff_eq(moved.translation, 1e-5));
        assert!(equipped.rotation.abs_diff_eq(moved.rotation, 1e-5));

        world.entity_mut(tool).insert(moved);
        app.update();
        assert!(
            app.world()
                .get::<Transform>(root)
                .unwrap()
                .translation
                .abs_diff_eq(hand_preview_pose(moved).translation, 1e-5)
        );

        app.world_mut().insert_resource(PlaytestState {
            active: true,
            ..default()
        });
        app.update();
        let world = app.world_mut();
        assert!(world.get_entity(root).is_err());
        assert!(
            world
                .query_filtered::<Entity, With<MeshMaterial3d<StandardMaterial>>>()
                .iter(world)
                .next()
                .is_none()
        );
        assert_eq!(world.get::<Visibility>(tool), Some(&Visibility::Hidden));
    }
}
