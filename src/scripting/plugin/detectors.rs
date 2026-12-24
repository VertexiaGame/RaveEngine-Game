use super::player_life::dispatch_args;
use crate::common::game::assets::components::Mesh;
use crate::common::game::bricks::components::Brick;
use crate::common::game::detectors::{
    ClickDetector, DetectorInput, DragFrame, DragStyle, Folder, Model, PointerAction, PointerRay,
    ResponseStyle,
};
use crate::common::net::player_life::PlayerLife;
use crate::scripting::ecs::{DetachedInstance, WorkspaceRoot};
use crate::scripting::userdata::cframe::CFrame;
use crate::scripting::userdata::instance::{Instance, detectors::*, hierarchy::parent_of};
use crate::scripting::userdata::ray::Ray;
use avian3d::prelude::*;
use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use mlua::prelude::*;

const STUD: f32 = 0.28;
const MAX_RAY_DISTANCE: f32 = 5000.0 * STUD;
const CAMERA_RANGE: f32 = 48.0;

#[derive(Clone, Copy)]
struct Hit {
    detector: Entity,
    parent: Entity,
    part: Entity,
    point: Vec3,
    normal: Vec3,
}

#[derive(Default)]
pub(crate) struct PointerState {
    pub hover: Option<Entity>,
    left: Option<Entity>,
    right: Option<Entity>,
    drag: Option<Grab>,
    generation: Option<u32>,
}

impl PointerState {
    pub fn is_active(&self) -> bool {
        self.hover.is_some() || self.is_captured()
    }

    pub fn is_captured(&self) -> bool {
        self.left.is_some() || self.right.is_some() || self.drag.is_some()
    }

    pub fn dragged(&self) -> Option<Entity> {
        self.drag.as_ref().map(|grab| grab.hit.detector)
    }

    pub fn right_pressed(&self) -> bool {
        self.right.is_some()
    }

    pub fn cancel(&mut self, world: &mut World, player: Entity) {
        if let Some(target) = self.hover.take() {
            emit(world, target, LEAVE, player, None, None);
        }
        self.left = None;
        self.right = None;
        self.end_drag(world, player);
    }

    fn end_drag(&mut self, world: &mut World, player: Entity) -> bool {
        let Some(grab) = self.drag.take() else {
            return false;
        };
        if let Ok(mut parent) = world.get_entity_mut(grab.hit.parent)
            && parent
                .get::<DragGoal>()
                .is_some_and(|goal| goal.detector == grab.hit.detector)
        {
            parent.remove::<DragGoal>();
            if grab.anchored_for_drag && parent.get::<RigidBody>() == Some(&RigidBody::Static) {
                parent.insert(RigidBody::Dynamic);
            }
        }
        if grab.perform {
            emit(world, grab.hit.detector, END, player, None, None);
        }
        grab.moved
    }

    pub fn maintain(&mut self, world: &mut World, player: Entity) {
        if self.generation.is_none_or(|generation| {
            !world
                .get::<PlayerLife>(player)
                .is_some_and(|life| life.accepts_input(generation))
        }) {
            self.cancel(world, player);
        } else if self.drag.as_ref().is_some_and(|grab| !grab.valid(world)) {
            self.left = None;
            self.end_drag(world, player);
        }
    }

    pub fn input(
        &mut self,
        world: &mut World,
        spatial: &mut Option<SystemState<SpatialQuery>>,
        player: Entity,
        input: DetectorInput,
        server: bool,
    ) -> Option<Entity> {
        self.maintain(world, player);
        let Some(player_position) = world
            .get::<Transform>(player)
            .map(|pose| pose.translation)
            .filter(|_| {
                world
                    .get::<PlayerLife>(player)
                    .is_some_and(|life| life.accepts_input(input.generation))
            })
        else {
            return None;
        };
        self.generation = Some(input.generation);
        if input.action == PointerAction::Cancel {
            self.cancel(world, player);
            return None;
        }
        let ray = input.ray.filter(|ray| valid_ray(*ray, player_position));
        let hit = ray
            .and_then(|ray| pick(world, spatial, player, player_position, ray))
            .filter(|hit| !server || input.target == Some(hit.detector));
        let target = hit.map(|hit| hit.detector);
        let hovered = if ray.is_some_and(|ray| ray.touch) {
            None
        } else {
            target
        };
        if self.hover != hovered {
            if let Some(previous) = std::mem::replace(&mut self.hover, hovered) {
                emit(world, previous, LEAVE, player, None, None);
            }
            if let Some(next) = hovered {
                emit(world, next, ENTER, player, None, None);
            }
        }
        match input.action {
            PointerAction::Press => {
                self.end_drag(world, player);
                self.left = target.filter(|&target| {
                    !server
                        || world
                            .get::<ClickDetector>(target)
                            .and_then(|detector| detector.drag.as_ref())
                            .is_none_or(|drag| !drag.locally)
                });
                if let Some((hit, ray)) = hit.zip(ray) {
                    self.drag = Grab::start(world, player, hit, ray, server);
                }
            }
            PointerAction::Release => {
                if let Some((grab, ray)) = self.drag.as_mut().zip(ray) {
                    grab.update(world, player, ray);
                }
                let pressed = self.left.take();
                if !self.end_drag(world, player)
                    && let Some(target) = target.filter(|&target| pressed == Some(target))
                {
                    emit(world, target, CLICK, player, None, None);
                }
            }
            PointerAction::RightPress => self.right = target,
            PointerAction::RightRelease => {
                let pressed = self.right.take();
                if let Some(target) = target.filter(|&target| pressed == Some(target)) {
                    emit(world, target, RIGHT_CLICK, player, None, None);
                }
            }
            PointerAction::Move => {
                if let Some((grab, ray)) = self.drag.as_mut().zip(ray) {
                    grab.update(world, player, ray);
                }
            }
            PointerAction::Cancel => {}
        }
        self.maintain(world, player);
        target
    }
}

fn valid_ray(ray: PointerRay, player_position: Vec3) -> bool {
    ray.origin.is_finite()
        && ray.origin.distance_squared(player_position) <= CAMERA_RANGE * CAMERA_RANGE
        && (ray.direction.length_squared() - 1.0).abs() < 0.001
        && (ray.view.length_squared() - 1.0).abs() < 0.001
        && ray.direction.dot(ray.view * Vec3::NEG_Z) > 0.0
}

fn workspace_ancestry(world: &World, part: Entity) -> impl Iterator<Item = Entity> + '_ {
    std::iter::successors(Some(part), |&entity| parent_of(world, entity))
        .take_while(|&entity| world.get::<DetachedInstance>(entity).is_none())
}

fn is_part(world: &World, entity: Entity) -> bool {
    world.get::<Brick>(entity).is_some() || world.get::<Mesh>(entity).is_some()
}

fn pick(
    world: &mut World,
    spatial: &mut Option<SystemState<SpatialQuery>>,
    player: Entity,
    player_position: Vec3,
    ray: PointerRay,
) -> Option<Hit> {
    let hit = spatial
        .get_or_insert_with(|| SystemState::new(world))
        .get(world)
        .ok()?
        .cast_ray(
            ray.origin,
            ray.direction,
            MAX_RAY_DISTANCE,
            true,
            &SpatialQueryFilter::from_excluded_entities([player]),
        )?;
    let part = hit.entity;
    if !is_part(world, part)
        || !workspace_ancestry(world, part)
            .any(|entity| world.get::<WorkspaceRoot>(entity).is_some())
    {
        return None;
    }
    let point = ray.origin + *ray.direction * hit.distance;
    let distance = point.distance(player_position) / STUD;
    for parent in workspace_ancestry(world, part) {
        let part_or_model = is_part(world, parent) || world.get::<Model>(parent).is_some();
        if !part_or_model && world.get::<Folder>(parent).is_none() {
            continue;
        }
        for detector in world
            .get::<Children>(parent)
            .into_iter()
            .flat_map(Children::iter)
        {
            if world.get::<DetachedInstance>(detector).is_none()
                && let Some(settings) = world.get::<ClickDetector>(detector)
                && settings.distance > 0.0
                && distance <= settings.distance
                && settings
                    .drag
                    .as_ref()
                    .is_none_or(|drag| part_or_model && drag.enabled)
            {
                return Some(Hit {
                    detector,
                    parent,
                    part,
                    point,
                    normal: hit.normal,
                });
            }
        }
    }
    None
}

#[derive(Component)]
pub(super) struct DragGoal {
    detector: Entity,
    position: Vec3,
    rotation: Quat,
    local_grip: Vec3,
    physical: bool,
}

struct Grab {
    hit: Hit,
    initial: Transform,
    reference: PointerRay,
    last_ray: PointerRay,
    offset: DragFrame,
    frame: DragFrame,
    perform: bool,
    physical: bool,
    anchored_for_drag: bool,
    moved: bool,
}

impl Grab {
    fn start(
        world: &mut World,
        player: Entity,
        hit: Hit,
        ray: PointerRay,
        server: bool,
    ) -> Option<Self> {
        let settings = world.get::<ClickDetector>(hit.detector)?.drag.as_ref()?;
        if server && settings.locally || world.get::<DragGoal>(hit.parent).is_some() {
            return None;
        }
        let perform = server
            || settings.locally
            || world
                .get::<lightyear::prelude::Replicated>(hit.detector)
                .is_none();
        let response = settings.response;
        let initial = world_pose(world, hit.parent)?;
        let dynamic = world
            .get::<RigidBody>(hit.parent)
            .is_some_and(RigidBody::is_dynamic);
        let physical = response == ResponseStyle::Physical && dynamic;
        let anchored = perform && response == ResponseStyle::Geometric && dynamic;
        if perform {
            world.entity_mut(hit.detector).insert(DragFrame::default());
            world.entity_mut(hit.parent).insert(DragGoal {
                detector: hit.detector,
                position: initial.translation,
                rotation: initial.rotation,
                local_grip: initial.rotation.inverse() * (hit.point - initial.translation),
                physical,
            });
            if anchored {
                world.entity_mut(hit.parent).insert((
                    RigidBody::Static,
                    LinearVelocity::ZERO,
                    AngularVelocity::ZERO,
                ));
            }
            if !server
                && response != ResponseStyle::Custom
                && let Some(pose) = world
                    .get::<crate::common::net::components::NetworkTransform>(hit.parent)
                    .cloned()
            {
                world
                    .entity_mut(hit.parent)
                    .insert(crate::client::detectors::LocalDragPose(pose));
            }
            emit(world, hit.detector, START, player, Some(ray), Some(hit));
        }
        Some(Self {
            hit,
            initial,
            reference: ray,
            last_ray: ray,
            offset: DragFrame::default(),
            frame: DragFrame::default(),
            perform,
            physical,
            anchored_for_drag: anchored,
            moved: false,
        })
    }

    fn valid(&self, world: &World) -> bool {
        world
            .get::<ChildOf>(self.hit.detector)
            .is_some_and(|parent| parent.parent() == self.hit.parent)
            && world
                .get::<ClickDetector>(self.hit.detector)
                .and_then(|detector| detector.drag.as_ref())
                .is_some_and(|drag| drag.enabled)
            && world.get_entity(self.hit.part).is_ok()
            && workspace_ancestry(world, self.hit.parent)
                .any(|entity| world.get::<WorkspaceRoot>(entity).is_some())
    }

    fn update(&mut self, world: &mut World, player: Entity, ray: PointerRay) {
        if ray == self.last_ray {
            return;
        }
        self.last_ray = ray;
        let Some(settings) = world
            .get::<ClickDetector>(self.hit.detector)
            .and_then(|detector| detector.drag.as_ref())
        else {
            return;
        };
        let style = match settings.style {
            DragStyle::BestForDevice if ray.touch => DragStyle::TranslatePlane,
            DragStyle::BestForDevice => DragStyle::TranslatePlaneOrLine,
            style => style,
        };
        if ray.modifier != self.reference.modifier
            && matches!(
                style,
                DragStyle::TranslatePlaneOrLine | DragStyle::TranslateLineOrPlane
            )
        {
            self.reference = ray;
            self.offset = self.frame;
        }
        let pivot = self.initial.translation + self.offset.translation;
        let grip = self.hit.point + self.offset.translation;
        let axis = settings.axis;
        let line = match style {
            DragStyle::TranslateLine => true,
            DragStyle::TranslateLineOrPlane => !ray.modifier,
            DragStyle::TranslatePlaneOrLine => ray.modifier,
            _ => false,
        };
        let motion = match style {
            DragStyle::RotateAxis => rotation_on_plane(self.reference, ray, pivot, axis),
            DragStyle::RotateTrackball => trackball(self.reference, ray, pivot),
            _ => {
                let point = |ray| {
                    if line {
                        line_point(ray, grip, axis)
                    } else {
                        let normal = if style == DragStyle::TranslateViewPlane {
                            self.last_ray.view * Vec3::NEG_Z
                        } else {
                            axis
                        };
                        plane_point(ray, grip, normal)
                    }
                };
                point(self.reference)
                    .zip(point(ray))
                    .map(|(start, end)| DragFrame {
                        translation: end - start,
                        rotation: Quat::IDENTITY,
                    })
            }
        };
        if let Some(motion) = motion {
            let mut translation = (self.offset.translation + motion.translation) / STUD;
            for axis in 0..3 {
                let min = settings.min_translation[axis];
                let max = settings.max_translation[axis];
                if min < max {
                    translation[axis] = translation[axis].clamp(min, max);
                }
            }
            self.frame = DragFrame {
                translation: translation * STUD,
                rotation: motion.rotation * self.offset.rotation,
            };
            self.moved |= self.frame.translation.length_squared() > 0.000001
                || self.frame.rotation.angle_between(Quat::IDENTITY) > 0.001;
            if self.perform {
                let response = settings.response;
                let inverse = self.initial.rotation.inverse();
                world.entity_mut(self.hit.detector).insert(DragFrame {
                    translation: inverse * self.frame.translation,
                    rotation: inverse * self.frame.rotation * self.initial.rotation,
                });
                if response != ResponseStyle::Custom {
                    self.apply(world);
                }
            }
        }
        if self.perform {
            emit(world, self.hit.detector, CONTINUE, player, Some(ray), None);
        }
    }

    fn apply(&self, world: &mut World) {
        let position = self.initial.translation + self.frame.translation;
        let rotation = self.frame.rotation * self.initial.rotation;
        if self.physical {
            if let Some(mut goal) = world.get_mut::<DragGoal>(self.hit.parent) {
                goal.position = position;
                goal.rotation = rotation;
            }
        } else {
            let parent = world.get::<ChildOf>(self.hit.parent).map(ChildOf::parent);
            let parent = parent
                .and_then(|entity| world_pose(world, entity))
                .unwrap_or_default();
            if let Some(mut transform) = world.get_mut::<Transform>(self.hit.parent) {
                transform.translation =
                    parent.compute_affine().inverse().transform_point3(position);
                transform.rotation = parent.rotation.inverse() * rotation;
            }
        }
    }
}

fn world_pose(world: &World, entity: Entity) -> Option<Transform> {
    let mut pose = *world.get::<Transform>(entity)?;
    let mut current = entity;
    while let Some(parent) = world.get::<ChildOf>(current).map(ChildOf::parent) {
        if let Some(transform) = world.get::<Transform>(parent) {
            pose = transform.mul_transform(pose);
        }
        current = parent;
    }
    Some(pose)
}

fn plane_point(ray: PointerRay, point: Vec3, normal: Vec3) -> Option<Vec3> {
    let dot = ray.direction.dot(normal);
    let distance = (point - ray.origin).dot(normal) / dot;
    (dot.abs() > 0.0001 && (0.0..=MAX_RAY_DISTANCE).contains(&distance))
        .then(|| ray.origin + *ray.direction * distance)
}

fn line_point(ray: PointerRay, point: Vec3, axis: Vec3) -> Option<Vec3> {
    let normal = axis.cross(ray.direction.cross(axis)).try_normalize()?;
    plane_point(ray, point, normal).map(|hit| point + axis * (hit - point).dot(axis))
}

fn rotation_on_plane(
    start: PointerRay,
    current: PointerRay,
    pivot: Vec3,
    axis: Vec3,
) -> Option<DragFrame> {
    let from = (plane_point(start, pivot, axis)? - pivot).try_normalize()?;
    let to = (plane_point(current, pivot, axis)? - pivot).try_normalize()?;
    let angle = axis.dot(from.cross(to)).atan2(from.dot(to));
    Some(DragFrame {
        rotation: Quat::from_axis_angle(axis, angle),
        ..default()
    })
}

fn trackball(start: PointerRay, current: PointerRay, pivot: Vec3) -> Option<DragFrame> {
    let normal = start.view * Vec3::NEG_Z;
    let radius = (pivot.distance(start.origin) * 0.12).max(STUD);
    let project = |ray| {
        let offset = plane_point(ray, pivot, normal)? - pivot;
        let height = (radius * radius - offset.length_squared()).max(0.0).sqrt();
        (offset - normal * height).try_normalize()
    };
    Some(DragFrame {
        rotation: Quat::from_rotation_arc(project(start)?, project(current)?),
        ..default()
    })
}

pub(super) fn apply_drag_forces(
    mut goals: Query<(&DragGoal, &ComputedMass, Option<&GravityScale>, Forces)>,
    gravity: Option<Res<Gravity>>,
) {
    let gravity = gravity.map_or(Vec3::ZERO, |gravity| gravity.0);
    for (goal, mass, scale, mut forces) in &mut goals {
        if goal.physical {
            let rotation = forces.rotation().0;
            let grip = forces.position().0 + rotation * goal.local_grip;
            let target = goal.position + goal.rotation * goal.local_grip;
            let acceleration = 100.0 * (target - grip)
                - 20.0 * forces.velocity_at_point(grip)
                - gravity * scale.map_or(1.0, |scale| scale.0);
            forces.apply_force_at_point(
                (mass.value() * acceleration).clamp_length_max(10_000_000.0),
                grip,
            );
            let turn = (goal.rotation * rotation.inverse()).to_scaled_axis();
            forces.apply_torque(
                (mass.value() * (100.0 * turn - 20.0 * forces.angular_velocity()))
                    .clamp_length_max(10_000.0),
            );
        }
    }
}

fn emit(
    world: &mut World,
    detector: Entity,
    signal: &'static str,
    player: Entity,
    ray: Option<PointerRay>,
    hit: Option<Hit>,
) {
    if world.get::<ClickDetector>(detector).is_none() || world.get_entity(player).is_err() {
        return;
    }
    dispatch_args(world, detector, signal, |lua| {
        let mut args = LuaMultiValue::new();
        args.push_back(Instance { entity: player }.into_lua(lua)?);
        if let Some(ray) = ray {
            args.push_back(
                Ray {
                    origin: ray.origin / STUD,
                    direction: *ray.direction,
                }
                .into_lua(lua)?,
            );
            args.push_back(
                CFrame {
                    position: ray.origin / STUD,
                    rotation: ray.view,
                }
                .into_lua(lua)?,
            );
            if let Some(hit) = hit {
                let rotation = hit.normal.try_normalize().map_or(Quat::IDENTITY, |normal| {
                    Quat::from_rotation_arc(Vec3::Y, normal)
                });
                args.push_back(
                    CFrame {
                        position: hit.point / STUD,
                        rotation,
                    }
                    .into_lua(lua)?,
                );
                args.push_back(Instance { entity: hit.part }.into_lua(lua)?);
            }
            args.push_back(LuaValue::Nil);
            args.push_back(LuaValue::Boolean(ray.modifier));
        }
        Ok(args)
    });
}
