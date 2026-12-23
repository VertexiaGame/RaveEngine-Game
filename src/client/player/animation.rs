use bevy::prelude::*;

pub const AVATAR_ROOT_OFFSET_Y: f32 = -0.7;
pub const AVATAR_STUD_SCALE: f32 = 0.28;

pub const LEFT_ARM_PIVOT: Vec3 = Vec3::new(-1.5, 3.9, 0.0);
pub const RIGHT_ARM_PIVOT: Vec3 = Vec3::new(1.5, 3.9, 0.0);
pub const LEFT_LEG_PIVOT: Vec3 = Vec3::new(-0.5, 2.0, 0.0);
pub const RIGHT_LEG_PIVOT: Vec3 = Vec3::new(0.5, 2.0, 0.0);
pub const HEAD_PIVOT: Vec3 = Vec3::new(0.0, 3.9, 0.0);

const WALK_SPEED_STUDS: f32 = 1.0;
const PHASE_PER_STUD: f32 = 0.8;
const POSE_TWEEN_RATE: f32 = 10.0;
const JUMP_ARM_TWEEN_RATE: f32 = 20.0;
const JUMP_ARM_RISE: f32 = 0.106;
const VELOCITY_SMOOTHING: f32 = 0.5;

pub const TOOL_ARM_POSE: Vec2 = Vec2::new(-std::f32::consts::FRAC_PI_2, 0.0);
pub(crate) const TOOL_FORWARD_SHIFT: f32 = 0.102;
pub const TOOL_ARM_POSE_OFFSET: Vec3 = Vec3::new(0.0, -0.396, -0.496 + TOOL_FORWARD_SHIFT);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AvatarLimbKind {
    Head,
    LeftArm,
    RightArm,
    LeftLeg,
    RightLeg,
}

impl AvatarLimbKind {
    pub const ALL: [AvatarLimbKind; 5] = [
        AvatarLimbKind::Head,
        AvatarLimbKind::LeftArm,
        AvatarLimbKind::RightArm,
        AvatarLimbKind::LeftLeg,
        AvatarLimbKind::RightLeg,
    ];

    pub fn pivot(&self) -> Vec3 {
        match self {
            AvatarLimbKind::Head => HEAD_PIVOT,
            AvatarLimbKind::LeftArm => LEFT_ARM_PIVOT,
            AvatarLimbKind::RightArm => RIGHT_ARM_PIVOT,
            AvatarLimbKind::LeftLeg => LEFT_LEG_PIVOT,
            AvatarLimbKind::RightLeg => RIGHT_LEG_PIVOT,
        }
    }

    pub fn part_name(&self) -> &'static str {
        match self {
            AvatarLimbKind::Head => "Head",
            AvatarLimbKind::LeftArm => "LeftArm",
            AvatarLimbKind::RightArm => "RightArm",
            AvatarLimbKind::LeftLeg => "LeftLeg",
            AvatarLimbKind::RightLeg => "RightLeg",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AvatarLocomotion {
    #[default]
    Idle,
    Walk,
    Jump,
    Fall,
}

#[derive(Component)]
pub struct AvatarLimb {
    pub kind: AvatarLimbKind,
    pub current: Vec2,
    pub offset: Vec3,
}

#[derive(Component)]
pub struct AvatarRig {
    pub limbs: [Entity; 5],
}

#[derive(Component)]
pub struct AvatarAnimState {
    pub locomotion: AvatarLocomotion,
    pub phase: f32,
    pub velocity: Vec3,
    pub last_position: Vec3,
    pub initialized: bool,
}

impl Default for AvatarAnimState {
    fn default() -> Self {
        Self {
            locomotion: AvatarLocomotion::Idle,
            phase: 0.0,
            velocity: Vec3::ZERO,
            last_position: Vec3::ZERO,
            initialized: false,
        }
    }
}

fn damp(current: f32, target: f32, rate: f32, delta_secs: f32) -> f32 {
    current + (target - current) * (1.0 - (-rate * delta_secs).exp())
}

fn tool_arm_shoulder_offset(offset: Vec3) -> Vec3 {
    let held = TOOL_ARM_POSE_OFFSET;
    let shoulder = Vec3::new(
        0.0,
        (held.y + held.z) * 0.5,
        (held.z - held.y) * 0.5,
    );
    let progress = offset.z / held.z;
    let rotation = Quat::from_rotation_x(TOOL_ARM_POSE.x * progress);
    let locomotion_offset = offset - held * progress;
    locomotion_offset + shoulder - rotation * shoulder
}

fn avatar_limb_transform(kind: AvatarLimbKind, angles: Vec2, offset: Vec3) -> Transform {
    let offset = if kind == AvatarLimbKind::LeftArm {
        tool_arm_shoulder_offset(offset)
    } else {
        offset
    };
    Transform::from_translation(kind.pivot() + offset)
        .with_rotation(Quat::from_euler(EulerRot::XYZ, angles.x, 0.0, angles.y))
}

pub(crate) fn raised_left_arm() -> Transform {
    avatar_limb_transform(AvatarLimbKind::LeftArm, TOOL_ARM_POSE, TOOL_ARM_POSE_OFFSET)
}

pub(crate) fn left_hand_grip() -> Transform {
    Transform::from_xyz(0.0, -1.8, 0.0)
        .with_rotation(Quat::from_rotation_x(-TOOL_ARM_POSE.x))
        .with_scale(Vec3::splat(1.0 / AVATAR_STUD_SCALE))
}

fn limb_pose_target(kind: AvatarLimbKind, locomotion: AvatarLocomotion, phase: f32, t: f32) -> Vec2 {
    match locomotion {
        AvatarLocomotion::Idle => {
            let sway = (t * 1.6).sin() * 0.03;
            match kind {
                AvatarLimbKind::Head => Vec2::new(sway * 0.5, 0.0),
                AvatarLimbKind::LeftArm | AvatarLimbKind::RightArm => {
                    let outward = match kind {
                        AvatarLimbKind::LeftArm => -0.02,
                        _ => 0.02,
                    };
                    Vec2::new(0.02 + sway, outward)
                }
                AvatarLimbKind::LeftLeg | AvatarLimbKind::RightLeg => Vec2::ZERO,
            }
        }
        AvatarLocomotion::Walk => {
            let swing = phase.sin();
            match kind {
                AvatarLimbKind::Head => Vec2::new((phase * 2.0).sin() * 0.02, 0.0),
                AvatarLimbKind::LeftArm => Vec2::new(-swing * 0.55, -0.02),
                AvatarLimbKind::RightArm => Vec2::new(swing * 0.55, 0.02),
                AvatarLimbKind::LeftLeg => Vec2::new(swing * 0.65, 0.0),
                AvatarLimbKind::RightLeg => Vec2::new(-swing * 0.65, 0.0),
            }
        }
        AvatarLocomotion::Jump => match kind {
            AvatarLimbKind::Head => Vec2::new(-0.1, 0.0),
            AvatarLimbKind::LeftArm | AvatarLimbKind::RightArm => {
                Vec2::new(-std::f32::consts::PI, 0.0)
            }
            AvatarLimbKind::LeftLeg => Vec2::new(0.1, -0.05),
            AvatarLimbKind::RightLeg => Vec2::new(0.1, 0.05),
        },
        AvatarLocomotion::Fall => {
            let dangle = (t * 2.2).sin() * 0.03;
            match kind {
                AvatarLimbKind::Head => Vec2::new(0.2 + dangle, 0.0),
                AvatarLimbKind::LeftArm => Vec2::new(-2.85 + dangle, -0.04),
                AvatarLimbKind::RightArm => Vec2::new(-2.85 + dangle, 0.04),
                AvatarLimbKind::LeftLeg => Vec2::new(0.1 + dangle, -0.04),
                AvatarLimbKind::RightLeg => Vec2::new(0.1 + dangle, 0.04),
            }
        }
    }
}

fn limb_pose(
    kind: AvatarLimbKind,
    locomotion: AvatarLocomotion,
    phase: f32,
    time: f32,
    tool_equipped: bool,
) -> (Vec2, Vec3, f32) {
    match (tool_equipped, locomotion, kind) {
        (true, _, AvatarLimbKind::LeftArm) => {
            (TOOL_ARM_POSE, TOOL_ARM_POSE_OFFSET, POSE_TWEEN_RATE)
        }
        (_, AvatarLocomotion::Jump, AvatarLimbKind::LeftArm | AvatarLimbKind::RightArm) => (
            limb_pose_target(kind, locomotion, phase, time),
            Vec3::Y * JUMP_ARM_RISE,
            JUMP_ARM_TWEEN_RATE,
        ),
        _ => (
            limb_pose_target(kind, locomotion, phase, time),
            Vec3::ZERO,
            POSE_TWEEN_RATE,
        ),
    }
}

fn locomotion_for(grounded: bool, velocity_studs: Vec3) -> AvatarLocomotion {
    if !grounded {
        if velocity_studs.y > 1.5 {
            return AvatarLocomotion::Jump;
        }
        return AvatarLocomotion::Fall;
    }
    if Vec2::new(velocity_studs.x, velocity_studs.z).length() > WALK_SPEED_STUDS {
        return AvatarLocomotion::Walk;
    }
    AvatarLocomotion::Idle
}

pub fn update_avatar_anim_state(
    mut roots: Query<(&crate::client::PlayerVisualChild, &mut AvatarAnimState), Without<super::ragdoll::AvatarRagdoll>>,
    players: Query<(
        &crate::common::net::components::Player,
        &GlobalTransform,
        Option<&crate::client::LocalPlayer>,
        Option<&crate::common::game::movement::PlayerMovementPlan>,
        Option<&crate::common::net::player_life::PlayerLife>,
    )>,
    time: Res<Time>,
) {
    let delta_secs = time.delta_secs();
    for (visual_child, mut anim) in &mut roots {
        let Ok((_, transform, local_opt, plan_opt, life)) = players.get(visual_child.parent) else {
            continue;
        };
        if life.is_some_and(|life| !life.is_alive()) {
            continue;
        }
        let position = transform.translation();
        if !anim.initialized {
            anim.last_position = position;
            anim.initialized = true;
        }

        let (velocity_ms, grounded) = match (local_opt, plan_opt) {
            (Some(_), Some(plan)) => (plan.velocity, plan.grounded),
            _ => {
                let raw = if delta_secs > 0.0001 {
                    (position - anim.last_position) / delta_secs
                } else {
                    Vec3::ZERO
                };
                let smoothed = anim.velocity.lerp(raw, VELOCITY_SMOOTHING);
                (smoothed, smoothed.y.abs() < 1.5 * AVATAR_STUD_SCALE)
            }
        };
        anim.velocity = velocity_ms;
        anim.last_position = position;

        let velocity_studs = velocity_ms / AVATAR_STUD_SCALE;
        anim.locomotion = locomotion_for(grounded, velocity_studs);

        if anim.locomotion == AvatarLocomotion::Walk {
            let speed = Vec2::new(velocity_studs.x, velocity_studs.z).length();
            anim.phase += delta_secs * speed * PHASE_PER_STUD;
        }
    }
}

pub fn pose_avatar_limbs(
    mut roots: Query<(
        &AvatarRig,
        &mut AvatarAnimState,
        &mut Transform,
        &crate::client::PlayerVisualChild,
    ), Without<super::ragdoll::AvatarRagdoll>>,
    people: Query<&crate::common::net::avatar::AvatarAppearance>,
    lives: Query<&crate::common::net::player_life::PlayerLife>,
    mut limbs: Query<(&mut AvatarLimb, &mut Transform), Without<AvatarRig>>,
    time: Res<Time>,
) {
    let delta_secs = time.delta_secs();
    let now = time.elapsed_secs();
    for (rig, anim, mut root_transform, visual_child) in &mut roots {
        if lives.get(visual_child.parent).is_ok_and(|life| !life.is_alive()) {
            continue;
        }
        let tool_equipped = people
            .get(visual_child.parent)
            .is_ok_and(|person| person.tool != 0);
        let mut bob = 0.0;
        if anim.locomotion == AvatarLocomotion::Walk {
            bob = (anim.phase * 2.0).sin() * 0.004;
        }
        root_transform.translation.y = AVATAR_ROOT_OFFSET_Y + bob;

        for (index, kind) in AvatarLimbKind::ALL.iter().enumerate() {
            let Ok((mut limb, mut limb_transform)) = limbs.get_mut(rig.limbs[index]) else {
                continue;
            };
            let (target, offset_target, tween_rate) =
                limb_pose(*kind, anim.locomotion, anim.phase, now, tool_equipped);
            limb.current.x = damp(limb.current.x, target.x, tween_rate, delta_secs);
            limb.current.y = damp(limb.current.y, target.y, tween_rate, delta_secs);
            limb.offset.x = damp(limb.offset.x, offset_target.x, tween_rate, delta_secs);
            limb.offset.y = damp(limb.offset.y, offset_target.y, tween_rate, delta_secs);
            limb.offset.z = damp(limb.offset.z, offset_target.z, tween_rate, delta_secs);
            let pose = avatar_limb_transform(*kind, limb.current, limb.offset);
            limb_transform.translation = pose.translation;
            limb_transform.rotation = pose.rotation;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::PlayerVisualChild;
    use crate::client::player::loader::AvatarBodyAssets;
    use crate::common::net::avatar::AvatarAppearance;
    use bevy::camera::primitives::{Aabb, MeshAabb};
    use bevy::ecs::system::RunSystemOnce;
    use std::time::Duration;

    fn body_bounds() -> impl Fn(&str) -> Aabb {
        let mut meshes = Assets::<Mesh>::default();
        let mut materials = Assets::<StandardMaterial>::default();
        let assets = AvatarBodyAssets::load(&mut meshes, &mut materials);
        move |name| {
            let part = assets.parts.iter().find(|part| part.name == name).unwrap();
            meshes.get(&part.mesh).unwrap().compute_aabb().unwrap()
        }
    }

    #[test]
    fn idle_limbs_rest_near_neutral() {
        for kind in AvatarLimbKind::ALL {
            let pose = limb_pose_target(kind, AvatarLocomotion::Idle, 0.0, 0.0);
            assert!(pose.x.abs() < 0.1, "{:?} idle rx too large", kind);
            assert!(pose.y.abs() < 0.1, "{:?} idle rz too large", kind);
        }
    }

    #[test]
    fn walk_swings_opposite_limbs_symmetrically() {
        let phase = 1.0;
        let left_arm = limb_pose_target(AvatarLimbKind::LeftArm, AvatarLocomotion::Walk, phase, 0.0);
        let right_arm =
            limb_pose_target(AvatarLimbKind::RightArm, AvatarLocomotion::Walk, phase, 0.0);
        let left_leg =
            limb_pose_target(AvatarLimbKind::LeftLeg, AvatarLocomotion::Walk, phase, 0.0);
        let right_leg =
            limb_pose_target(AvatarLimbKind::RightLeg, AvatarLocomotion::Walk, phase, 0.0);
        assert!((left_arm.x + right_arm.x).abs() < 1e-6);
        assert!((left_leg.x + right_leg.x).abs() < 1e-6);
        assert!(left_arm.x * left_leg.x < 0.0);
        assert!(left_arm.x.abs() > 0.3);
        assert!(left_leg.x.abs() > 0.3);
    }

    #[test]
    fn jump_arms_raise_into_aligned_shoulders() {
        let bounds = body_bounds();
        let torso = bounds("Torso");
        for (kind, side) in [
            (AvatarLimbKind::LeftArm, -1.0),
            (AvatarLimbKind::RightArm, 1.0),
        ] {
            let (pose, offset, rate) = limb_pose(kind, AvatarLocomotion::Jump, 0.0, 0.0, false);
            let rotation = Quat::from_euler(EulerRot::XYZ, pose.x, 0.0, pose.y);
            let arm = bounds(kind.part_name());
            let inner_x = arm.center.x - side * arm.half_extents.x;
            let torso_edge = torso.center.x + side * torso.half_extents.x;
            let pivot = kind.pivot();
            let shoulder = Vec3::new(inner_x, arm.max().y, arm.center.z);
            let raised_shoulder = pivot + offset + rotation * (shoulder - pivot);

            assert!((rotation * Vec3::NEG_Y - Vec3::Y).length() < 0.001);
            assert!((raised_shoulder.x - torso_edge).abs() < 0.001);
            assert!((torso.max().y - raised_shoulder.y - 0.1).abs() < 0.001);
            assert!((damp(0.0, pose.x, rate, 0.25) - pose.x).abs() < 0.03);
        }
    }

    #[test]
    fn jump_legs_keep_a_slight_spread() {
        for kind in [AvatarLimbKind::LeftLeg, AvatarLimbKind::RightLeg] {
            let pose = limb_pose_target(kind, AvatarLocomotion::Jump, 0.0, 0.0);
            assert!(pose.y.abs() <= 0.1, "{:?} legs too spread", kind);
            assert!(pose.y.abs() > 0.0, "{:?} legs not spread", kind);
        }
    }

    #[test]
    fn fall_dangles_limbs_with_raised_arms() {
        for kind in [AvatarLimbKind::LeftArm, AvatarLimbKind::RightArm] {
            let pose = limb_pose_target(kind, AvatarLocomotion::Fall, 0.0, 0.0);
            assert!(pose.x < -2.0, "{:?} fall arms not raised", kind);
            assert!(pose.y.abs() <= 0.05, "{:?} fall arms too splayed", kind);
        }
        for kind in [AvatarLimbKind::LeftLeg, AvatarLimbKind::RightLeg] {
            let pose = limb_pose_target(kind, AvatarLocomotion::Fall, 0.0, 0.0);
            assert!(pose.y.abs() <= 0.06, "{:?} fall legs too spread", kind);
            assert!(pose.y.abs() > 0.0, "{:?} fall legs not spread", kind);
        }
        let head = limb_pose_target(AvatarLimbKind::Head, AvatarLocomotion::Fall, 0.0, 0.0);
        assert!(head.x > 0.0, "fall head not drooping");
    }

    #[test]
    fn locomotion_selects_expected_states() {
        assert_eq!(
            locomotion_for(true, Vec3::ZERO),
            AvatarLocomotion::Idle
        );
        assert_eq!(
            locomotion_for(true, Vec3::new(8.0, 0.0, 0.0)),
            AvatarLocomotion::Walk
        );
        assert_eq!(
            locomotion_for(false, Vec3::new(0.0, 8.0, 0.0)),
            AvatarLocomotion::Jump
        );
        assert_eq!(
            locomotion_for(false, Vec3::new(0.0, -8.0, 0.0)),
            AvatarLocomotion::Fall
        );
    }

    #[test]
    fn damp_converges_toward_target() {
        let mut value = 0.0;
        for _ in 0..120 {
            value = damp(value, 1.0, 10.0, 1.0 / 60.0);
        }
        assert!((value - 1.0).abs() < 0.01);
        assert_eq!(damp(2.0, 2.0, 10.0, 1.0 / 60.0), 2.0);
    }

    #[test]
    fn tool_pose_overrides_only_the_left_arm_during_jump() {
        let held_pose =
            |kind, equipped| limb_pose(kind, AvatarLocomotion::Jump, 0.0, 0.0, equipped);
        let (pose, offset, rate) = held_pose(AvatarLimbKind::LeftArm, true);
        assert_eq!(
            (pose, offset, rate),
            (TOOL_ARM_POSE, TOOL_ARM_POSE_OFFSET, POSE_TWEEN_RATE)
        );
        for kind in [AvatarLimbKind::RightArm, AvatarLimbKind::Head] {
            assert_eq!(held_pose(kind, true), held_pose(kind, false));
        }
    }

    #[test]
    fn tool_swing_keeps_the_shoulder_centered_and_hand_above_rest() {
        let kind = AvatarLimbKind::LeftArm;
        let pivot = kind.pivot();
        let bounds = body_bounds();
        let torso = bounds("Torso");
        let sleeve = bounds(kind.part_name());
        let shoulder = Vec3::new(pivot.x, sleeve.max().y - sleeve.half_extents.z, sleeve.center.z);
        let hand = Vec3::new(pivot.x, sleeve.min().y, sleeve.center.z);

        let mut world = World::new();
        world.insert_resource(Time::<()>::default());
        let player = world.spawn(AvatarAppearance::for_uid(1)).id();
        let arm = world
            .spawn((
                Transform::from_translation(pivot),
                AvatarLimb {
                    kind,
                    current: Vec2::ZERO,
                    offset: Vec3::ZERO,
                },
            ))
            .id();
        world.spawn((
            AvatarRig {
                limbs: AvatarLimbKind::ALL.map(|limb| {
                    if limb == kind {
                        arm
                    } else {
                        Entity::PLACEHOLDER
                    }
                }),
            },
            AvatarAnimState::default(),
            PlayerVisualChild { parent: player },
            Transform::IDENTITY,
        ));

        for (tool, frames) in [(1007, 3), (0, 2), (1007, 60), (0, 60)] {
            world.get_mut::<AvatarAppearance>(player).unwrap().tool = tool;
            for frame in 0..frames {
                world
                    .resource_mut::<Time>()
                    .advance_by(Duration::from_secs_f32(1.0 / 60.0));
                world.run_system_once(pose_avatar_limbs).unwrap();
                let transform = world.get::<Transform>(arm).unwrap();
                let center = transform.transform_point(shoulder - pivot);
                let wrist = transform.transform_point(hand - pivot);
                assert!(
                    center.abs_diff_eq(shoulder, 0.025),
                    "tool {tool}, frame {frame}, shoulder {center}"
                );
                assert!(
                    wrist.y >= hand.y - 0.002,
                    "tool {tool}, frame {frame}, hand {wrist}"
                );
            }
            if tool != 0 && frames == 60 {
                let transform = world.get::<Transform>(arm).unwrap();
                let corner = transform.transform_point(Vec3::from(sleeve.max()) - pivot);
                assert!((corner.x - torso.min().x).abs() < 0.001);
                assert!((corner.y - torso.max().y).abs() < 0.005);
                assert!((corner.z - torso.min().z).abs() < 0.001);
            }
        }
    }

    #[test]
    fn tool_pose_overrides_walk_swing() {
        let walk = limb_pose_target(AvatarLimbKind::LeftArm, AvatarLocomotion::Walk, 1.0, 0.0);
        let (held, _, _) = limb_pose(
            AvatarLimbKind::LeftArm,
            AvatarLocomotion::Walk,
            1.0,
            0.0,
            true,
        );
        assert!((held.x - walk.x).abs() > 0.4);
    }
}
