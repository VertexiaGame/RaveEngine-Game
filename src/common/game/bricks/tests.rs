use crate::common::game::bricks::material::*;
use crate::common::game::bricks::mesh::*;
use crate::common::game::bricks::visibility::*;
use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::RunSystemOnce;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy::render::mesh::{Indices, PrimitiveTopology};
    use crate::common::game::bricks::*;
    use bevy::render::mesh::VertexAttributeValues;

    #[test]
    fn brick_finish_matches_satin_plastic() {
        assert!(BRICK_PERCEPTUAL_ROUGHNESS <= 0.6);
        assert!(BRICK_PERCEPTUAL_ROUGHNESS >= 0.4);
        assert_eq!(BRICK_METALLIC, 0.0);
        assert!(BRICK_REFLECTANCE >= 0.4 && BRICK_REFLECTANCE <= 0.6);
    }

    #[test]
    fn studs_fade_before_shadow_and_hide_lod() {
        for distance in [
            crate::common::core::performance::ViewDistance::Low,
            crate::common::core::performance::ViewDistance::Medium,
            crate::common::core::performance::ViewDistance::High,
        ] {
            let (shadow, hide) = distance.brick_lod_distances();
            assert!(shadow > 0.0);
            assert!(hide > shadow);
            assert!(STUD_FADE_END_DISTANCE < shadow);
        }
    }

    #[test]
    fn studs_shader_preserves_base_color_when_faded() {
        let wgsl = include_str!("../../../../assets/shaders/studs.wgsl");
        assert!(wgsl.contains("fade > 0.0005"));
        assert!(wgsl.contains("pbr_input.N + detail.slope"));
        assert!(wgsl.contains("fade * (1.0 - smoothstep"));
        assert!(wgsl.contains("(sample.a - 1.0) * strength"));
        assert!(wgsl.contains("(shade - 1.0) * strength"));
    }

    #[test]
    fn studs_shader_keeps_brick_finish() {
        let wgsl = include_str!("../../../../assets/shaders/studs.wgsl");
        assert!(!wgsl.contains("perceptual_roughness"));
        assert!(!wgsl.contains("metallic"));
        assert!(!wgsl.contains("reflectance"));
    }

    #[test]
    fn studs_shader_softens_steep_normals() {
        let wgsl = include_str!("../../../../assets/shaders/studs.wgsl");
        assert!(wgsl.contains("sample.rg * 2.0 - 1.0"));
        assert!(wgsl.contains("0.55 * strength"));
    }

    #[test]
    fn stud_fade_end_matches_shader() {
        let wgsl = include_str!("../../../../assets/shaders/studs.wgsl");
        let line = wgsl
            .lines()
            .find(|l| l.contains("- dist) /"))
            .expect("studs fade");
        let end: f32 = line
            .split("- dist")
            .next()
            .unwrap()
            .rsplit('(')
            .next()
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        assert!((end - STUD_FADE_END_DISTANCE).abs() < 1e-6);
    }

    fn read_mesh_attributes(mesh: &Mesh) -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<u32>) {
        let positions = match mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap() {
            VertexAttributeValues::Float32x3(values) => values.clone(),
            other => panic!("unexpected position format: {:?}", other),
        };
        let normals = match mesh.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap() {
            VertexAttributeValues::Float32x3(values) => values.clone(),
            other => panic!("unexpected normal format: {:?}", other),
        };
        let indices = match mesh.indices().unwrap() {
            Indices::U32(values) => values.clone(),
            other => panic!("unexpected index format: {:?}", other),
        };
        (positions, normals, indices)
    }

    #[test]
    fn transparent_bricks_skip_shadow_receive() {
        let mut app = App::new();
        app.add_systems(Update, sync_transparent_brick_shadow_receive);
        let opaque = app
            .world_mut()
            .spawn((
                components::Brick,
                components::BrickColor {
                    color: Color::srgb(0.84, 0.24, 0.16),
                },
            ))
            .id();
        let faded = app
            .world_mut()
            .spawn((
                components::Brick,
                components::BrickColor {
                    color: Color::srgba(0.84, 0.24, 0.16, 0.5),
                },
            ))
            .id();
        app.update();
        assert!(app.world().get::<NotShadowReceiver>(opaque).is_none());
        assert!(app.world().get::<NotShadowReceiver>(faded).is_some());

        app.world_mut()
            .get_mut::<components::BrickColor>(opaque)
            .unwrap()
            .color = Color::srgba(0.84, 0.24, 0.16, 0.25);
        app.update();
        assert!(app.world().get::<NotShadowReceiver>(opaque).is_some());

        app.world_mut()
            .get_mut::<components::BrickColor>(opaque)
            .unwrap()
            .color = Color::srgb(0.84, 0.24, 0.16);
        app.update();
        assert!(app.world().get::<NotShadowReceiver>(opaque).is_none());
    }

    #[test]
    fn beveled_block_mesh_has_expected_topology() {
        let mesh = block_brick_mesh(Vec3::ONE);
        let (positions, normals, indices) = read_mesh_attributes(&mesh);
        let s = BLOCK_EDGE_SEGMENTS;
        let expected_vertices = 6 * 4 + 12 * 2 * (s + 1) + 8 * (s + 1) * (s + 1);
        let expected_indices = 6 * 6 + 12 * s * 6 + 8 * (s * s * 6 - s * 3);
        assert_eq!(positions.len(), expected_vertices);
        assert_eq!(normals.len(), expected_vertices);
        assert_eq!(indices.len(), expected_indices);
        assert_eq!(indices.len() / 3, 108, "keep the per-block geometry budget low");
    }

    #[test]
    fn graphics_quality_reuses_the_right_mesh_for_moving_bricks() {
        use crate::common::core::performance::{GraphicsSettings, ViewDistance};

        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<BrickMaterialCache>()
            .insert_resource(GraphicsSettings {
                view_distance: ViewDistance::Low,
                ..default()
            })
            .init_resource::<components::WorkspaceDisableBevels>()
            .add_systems(Update, update_brick_meshes_on_shape_change);
        let block = app.world_mut().spawn((
            components::Brick,
            components::BrickShapeComponent::default(),
            Transform::IDENTITY,
        )).id();
        let sphere = app.world_mut().spawn((
            components::Brick,
            components::BrickShapeComponent { shape: components::BrickShape::Sphere, disable_bevel: false },
            Transform::IDENTITY,
        )).id();
        let mesh = |app: &App, entity| app.world().get::<Mesh3d>(entity).unwrap().0.id();
        let triangles = |app: &App, entity| {
            app.world().resource::<Assets<Mesh>>()
                .get(mesh(app, entity)).unwrap().indices().unwrap().len() / 3
        };

        app.update();
        let low_block = mesh(&app, block);
        assert_eq!(triangles(&app, block), 12);
        assert_eq!(triangles(&app, sphere), 432);

        app.world_mut().get_mut::<Transform>(block).unwrap().translation = Vec3::X;
        app.update();
        assert_eq!(mesh(&app, block), low_block);

        app.world_mut().resource_mut::<GraphicsSettings>().view_distance = ViewDistance::High;
        app.update();
        assert_eq!(triangles(&app, block), 108);
        assert_eq!(triangles(&app, sphere), 3072);

        app.world_mut().resource_mut::<GraphicsSettings>().view_distance = ViewDistance::Low;
        app.update();
        assert_eq!(mesh(&app, block), low_block);
    }

    #[test]
    fn workspace_bevel_override_preserves_individual_brick_settings() {
        use components::{BrickShapeComponent, WorkspaceDisableBevels};

        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<BrickMaterialCache>()
            .init_resource::<WorkspaceDisableBevels>()
            .add_systems(Update, update_brick_meshes_on_shape_change);

        let spawn_block = |app: &mut App| {
            app.world_mut()
                .spawn((components::Brick, BrickShapeComponent::default(), Transform::IDENTITY))
                .id()
        };
        let first = spawn_block(&mut app);
        let second = spawn_block(&mut app);
        let mesh = |app: &App, entity| app.world().get::<Mesh3d>(entity).unwrap().0.id();

        app.update();
        let beveled = mesh(&app, first);
        app.world_mut().get_mut::<BrickShapeComponent>(first).unwrap().disable_bevel = true;
        app.update();
        let square = mesh(&app, first);
        assert_ne!(square, beveled);
        assert_eq!(mesh(&app, second), beveled);
        assert_eq!(app.world().resource::<Assets<Mesh>>().get(square).unwrap().count_vertices(), 24);

        app.world_mut().resource_mut::<WorkspaceDisableBevels>().0 = true;
        let third = spawn_block(&mut app);
        app.update();
        assert_eq!(mesh(&app, first), square);
        assert_eq!(mesh(&app, second), square);
        assert_eq!(mesh(&app, third), square);

        app.world_mut().resource_mut::<WorkspaceDisableBevels>().0 = false;
        app.update();
        assert_eq!(mesh(&app, first), square);
        assert_eq!(mesh(&app, second), beveled);
        assert_eq!(mesh(&app, third), beveled);

        let server_settings = app.world_mut()
            .spawn((
                crate::common::net::components::ReplicatedDisableBevels,
                lightyear::prelude::Replicated,
            ))
            .id();
        app.update();
        assert_eq!(mesh(&app, second), square);

        app.world_mut().despawn(server_settings);
        app.update();
        assert_eq!(mesh(&app, first), square);
        assert_eq!(mesh(&app, second), beveled);
    }

    #[test]
    fn distance_lod_updates_for_new_and_moving_bricks_and_settings() {
        use crate::common::core::performance::{GraphicsSettings, ViewDistance};

        let mut app = App::new();
        app.insert_resource(GraphicsSettings::default())
            .add_systems(Update, optimize_brick_visibility);
        app.world_mut().spawn((Camera3d::default(), Camera::default(), GlobalTransform::IDENTITY));
        app.update();

        let brick = app.world_mut().spawn((
            components::Brick,
            components::BrickColor::default(),
            components::BrickShapeComponent::default(),
            GlobalTransform::from_translation(Vec3::new(300.0, 0.0, 0.0)),
            Visibility::Inherited,
        )).id();
        app.update();
        assert_eq!(app.world().get::<Visibility>(brick), Some(&Visibility::Hidden));

        *app.world_mut().get_mut::<GlobalTransform>(brick).unwrap() =
            GlobalTransform::from_translation(Vec3::new(110.0, 0.0, 0.0));
        app.world_mut().resource_mut::<GraphicsSettings>().view_distance = ViewDistance::Low;
        app.update();
        assert_eq!(app.world().get::<Visibility>(brick), Some(&Visibility::Hidden));

        app.world_mut().resource_mut::<GraphicsSettings>().view_distance = ViewDistance::High;
        app.update();
        assert_eq!(app.world().get::<Visibility>(brick), Some(&Visibility::Inherited));

        *app.world_mut().get_mut::<GlobalTransform>(brick).unwrap() = GlobalTransform::IDENTITY;
        app.update();
        assert!(app.world().get::<NotShadowCaster>(brick).is_none());
    }

    #[test]
    fn plain_brick_material_tracks_color_changes_without_a_camera() {
        type Plain = ExtendedMaterial<StandardMaterial, studs::ShadowOpacityExtension>;

        let mut app = App::new();
        app.init_resource::<Assets<Plain>>()
            .init_resource::<Assets<ExtendedMaterial<StandardMaterial, studs::StudsExtension>>>()
            .init_resource::<BrickMaterialCache>()
            .insert_resource(WorkspaceShowStuds { enabled: false })
            .insert_resource(studs::StudsAssets {
                stud: default(),
                inlet: default(),
            })
            .add_systems(Update, sync_brick_materials);
        let brick = app.world_mut().spawn((components::Brick, components::BrickColor::default())).id();
        app.update();
        let original = app.world().get::<MeshMaterial3d<Plain>>(brick).unwrap().0.id();

        let white = Color::srgb(1.0, 1.0, 1.0);
        app.world_mut().get_mut::<components::BrickColor>(brick).unwrap().color = white;
        app.update();
        let recolored = app.world().get::<MeshMaterial3d<Plain>>(brick).unwrap().0.id();
        assert_ne!(original, recolored);
        let material = app.world().resource::<Assets<Plain>>().get(recolored).unwrap();
        assert_eq!(material.base.base_color, white);

        app.update();
        assert_eq!(app.world().get::<MeshMaterial3d<Plain>>(brick).unwrap().0.id(), recolored);
    }

    fn assert_winding_matches_normals(scale: Vec3) {
        let mesh = block_brick_mesh(scale);
        let (positions, normals, indices) = read_mesh_attributes(&mesh);
        for tri in indices.chunks(3) {
            let a = Vec3::from(positions[tri[0] as usize]);
            let b = Vec3::from(positions[tri[1] as usize]);
            let c = Vec3::from(positions[tri[2] as usize]);
            let face_normal = (b - a).cross(c - a).normalize();
            assert!(face_normal.is_finite());
            let mut average_normal = Vec3::ZERO;
            for vertex_index in tri {
                let vertex_normal = Vec3::from(normals[*vertex_index as usize]);
                assert!(vertex_normal.length() > 0.999 && vertex_normal.length() < 1.001);
                average_normal += vertex_normal;
            }
            assert!(face_normal.dot(average_normal.normalize()) > 0.9);
        }
    }

    #[test]
    fn beveled_block_mesh_winding_matches_normals() {
        assert_winding_matches_normals(Vec3::ONE);
        assert_winding_matches_normals(Vec3::new(2.0, 2.0, 2.0));
        assert_winding_matches_normals(Vec3::new(2.5, 1.0, 1.5));
    }

    #[test]
    fn beveled_block_mesh_stays_inside_box() {
        for scale in [
            Vec3::ONE,
            Vec3::new(3.0, 3.0, 3.0),
            Vec3::new(2.5, 1.0, 1.5),
        ] {
            let mesh = block_brick_mesh(scale);
            let (positions, _, _) = read_mesh_attributes(&mesh);
            for p in positions {
                assert!(p[0].abs() <= BLOCK_HALF_EXTENTS[0] + 1e-5);
                assert!(p[1].abs() <= BLOCK_HALF_EXTENTS[1] + 1e-5);
                assert!(p[2].abs() <= BLOCK_HALF_EXTENTS[2] + 1e-5);
            }
        }
    }

    #[test]
    fn beveled_block_mesh_rounds_edges() {
        let mesh = block_brick_mesh(Vec3::ONE);
        let (positions, _, _) = read_mesh_attributes(&mesh);
        let h = BLOCK_HALF_EXTENTS;
        let r = [
            (BLOCK_EDGE_RADIUS / 1.0).min(h[0]),
            (BLOCK_EDGE_RADIUS / 1.0).min(h[1]),
            (BLOCK_EDGE_RADIUS / 1.0).min(h[2]),
        ];
        let inner = [h[0] - r[0], h[1] - r[1], h[2] - r[2]];
        let contains = |p: [f32; 3]| {
            positions.iter().any(|v| {
                (v[0] - p[0]).abs() < 1e-5
                    && (v[1] - p[1]).abs() < 1e-5
                    && (v[2] - p[2]).abs() < 1e-5
            })
        };
        assert!(contains([h[0], inner[1], inner[2]]));
        let c = std::f32::consts::FRAC_1_SQRT_2;
        assert!(contains([
            inner[0] + r[0] * c,
            inner[1] + r[1] * c,
            inner[2]
        ]));
        let alpha = std::f32::consts::FRAC_PI_2 / BLOCK_EDGE_SEGMENTS as f32;
        let n = [
            alpha.sin() * alpha.cos(),
            alpha.sin() * alpha.sin(),
            alpha.cos(),
        ];
        assert!(contains([
            inner[0] + r[0] * n[0],
            inner[1] + r[1] * n[1],
            inner[2] + r[2] * n[2]
        ]));
        assert!(!contains([h[0], h[1], h[2]]));
    }

    #[test]
    fn beveled_block_mesh_keeps_constant_world_radius() {
        for scale in [
            Vec3::ONE,
            Vec3::new(3.0, 3.0, 3.0),
            Vec3::new(2.5, 1.0, 1.5),
        ] {
            let mesh = block_brick_mesh(scale);
            let (positions, _, _) = read_mesh_attributes(&mesh);
            let h = BLOCK_HALF_EXTENTS;
            let r = BLOCK_EDGE_RADIUS
                .min(scale.x * h[0])
                .min(scale.y * h[1])
                .min(scale.z * h[2]);
            let world = positions
                .iter()
                .map(|p| [p[0] * scale.x, p[1] * scale.y, p[2] * scale.z])
                .collect::<Vec<_>>();
            let c = std::f32::consts::FRAC_1_SQRT_2;
            let expected = [
                scale.x * h[0] - r + r * c,
                scale.y * h[1] - r + r * c,
                scale.z * (h[2] - r / scale.z),
            ];
            assert!(world.iter().any(|v| {
                (v[0] - expected[0]).abs() < 1e-5
                    && (v[1] - expected[1]).abs() < 1e-5
                    && (v[2] - expected[2]).abs() < 1e-5
            }));
        }
    }

    fn assert_flat_mesh_winding_matches_normals(mesh: &Mesh) {
        let (positions, normals, indices) = read_mesh_attributes(mesh);
        for tri in indices.chunks(3) {
            let a = Vec3::from(positions[tri[0] as usize]);
            let b = Vec3::from(positions[tri[1] as usize]);
            let c = Vec3::from(positions[tri[2] as usize]);
            let face_normal = (b - a).cross(c - a).normalize();
            assert!(face_normal.is_finite());
            let mut average_normal = Vec3::ZERO;
            for vertex_index in tri {
                let vertex_normal = Vec3::from(normals[*vertex_index as usize]);
                assert!(vertex_normal.length() > 0.999 && vertex_normal.length() < 1.001);
                average_normal += vertex_normal;
            }
            assert!(face_normal.dot(average_normal.normalize()) > 0.9);
        }
    }

    fn assert_mesh_inside_half_extents(mesh: &Mesh, half: Vec3) {
        let (positions, _, _) = read_mesh_attributes(mesh);
        for p in positions {
            assert!(p[0].abs() <= half.x + 1e-5);
            assert!(p[1].abs() <= half.y + 1e-5);
            assert!(p[2].abs() <= half.z + 1e-5);
        }
    }

    #[test]
    fn wedge_mesh_matches_roblox_ramp_geometry() {
        let mesh = wedge_brick_mesh();
        let half = Vec3::new(
            BLOCK_HALF_EXTENTS[0],
            BLOCK_HALF_EXTENTS[1],
            BLOCK_HALF_EXTENTS[2],
        );
        assert_mesh_inside_half_extents(&mesh, half);
        assert_flat_mesh_winding_matches_normals(&mesh);
        let (positions, _, _) = read_mesh_attributes(&mesh);
        let top_count = positions
            .iter()
            .filter(|p| (p[1] - half.y).abs() < 1e-5)
            .count();
        assert!(top_count > 0);
        for p in positions.iter().filter(|p| (p[1] - half.y).abs() < 1e-5) {
            assert!((p[2] - half.z).abs() < 1e-5);
        }
        let bottom_count = positions
            .iter()
            .filter(|p| (p[1] + half.y).abs() < 1e-5)
            .count();
        assert!(bottom_count >= 4);
    }

    #[test]
    fn corner_wedge_mesh_matches_roblox_corner_geometry() {
        let mesh = corner_wedge_brick_mesh();
        let half = Vec3::new(
            BLOCK_HALF_EXTENTS[0],
            BLOCK_HALF_EXTENTS[1],
            BLOCK_HALF_EXTENTS[2],
        );
        assert_mesh_inside_half_extents(&mesh, half);
        assert_flat_mesh_winding_matches_normals(&mesh);
        let (positions, _, _) = read_mesh_attributes(&mesh);
        let apex = [half.x, half.y, -half.z];
        assert!(positions.iter().any(|v| {
            (v[0] - apex[0]).abs() < 1e-5
                && (v[1] - apex[1]).abs() < 1e-5
                && (v[2] - apex[2]).abs() < 1e-5
        }));
        let top_count = positions
            .iter()
            .filter(|p| (p[1] - half.y).abs() < 1e-5)
            .count();
        assert_eq!(top_count, 4);
    }

    #[test]
    fn cylinder_mesh_axis_matches_roblox_x_axis() {
        let mesh = cylinder_brick_mesh();
        let (positions, _, _) = read_mesh_attributes(&mesh);
        let min_x = positions.iter().map(|p| p[0]).fold(f32::MAX, f32::min);
        let max_x = positions.iter().map(|p| p[0]).fold(f32::MIN, f32::max);
        assert!((min_x + CYLINDER_HALF_HEIGHT).abs() < 1e-4);
        assert!((max_x - CYLINDER_HALF_HEIGHT).abs() < 1e-4);
        for p in &positions {
            let radial = (p[1] * p[1] + p[2] * p[2]).sqrt();
            assert!(radial <= CYLINDER_RADIUS + 1e-4);
        }
        let half = Vec3::new(
            CYLINDER_HALF_HEIGHT,
            CYLINDER_RADIUS,
            CYLINDER_RADIUS,
        );
        assert_mesh_inside_half_extents(&mesh, half);
    }

    #[test]
    fn brick_colliders_are_exact_convex_shapes() {
        use avian3d::parry::shape::TypedShape;
        use avian3d::prelude::SimpleCollider;
        let block = brick_collider_for_shape(components::BrickShape::Block);
        assert!(matches!(
            block.shape().as_typed_shape(),
            TypedShape::Cuboid(_)
        ));
        let ball = brick_collider_for_shape(components::BrickShape::Sphere);
        assert!(matches!(
            ball.shape().as_typed_shape(),
            TypedShape::Ball(_)
        ));
        let cylinder = brick_collider_for_shape(components::BrickShape::Cylinder);
        assert!(matches!(
            cylinder.shape().as_typed_shape(),
            TypedShape::ConvexPolyhedron(_)
        ));
        let wedge = brick_collider_for_shape(components::BrickShape::Wedge);
        assert!(matches!(
            wedge.shape().as_typed_shape(),
            TypedShape::ConvexPolyhedron(_)
        ));
        let corner = brick_collider_for_shape(components::BrickShape::CornerWedge);
        assert!(matches!(
            corner.shape().as_typed_shape(),
            TypedShape::ConvexPolyhedron(_)
        ));
        for shape in [
            components::BrickShape::Block,
            components::BrickShape::Wedge,
            components::BrickShape::CornerWedge,
            components::BrickShape::Cylinder,
        ] {
            let collider = brick_collider_for_shape(shape);
            let aabb = collider.aabb(Vec3::ZERO, Quat::IDENTITY);
            let half = brick_bounding_half_extents(shape);
            assert!((aabb.min + half).length() < 1e-3);
            assert!((aabb.max - half).length() < 1e-3);
        }
    }

    #[test]
    fn cylinder_collider_keeps_a_consistent_radius_as_it_rolls() {
        use avian3d::prelude::SimpleCollider;

        let mut collider = brick_collider_for_shape(components::BrickShape::Cylinder);
        collider.set_scale(Vec3::new(0.5, 2.0, 2.0), 32);
        let radius = CYLINDER_RADIUS * 2.0;

        for degrees in 0..360 {
            let rotation = Quat::from_rotation_x((degrees as f32).to_radians());
            let height = collider.aabb(Vec3::ZERO, rotation).max.y;
            assert!((height - radius).abs() <= radius * 0.001);
        }
    }

    #[test]
    fn cylinder_collider_matches_mesh_under_non_uniform_scale() {
        use avian3d::prelude::SimpleCollider;
        let rotations = [
            Quat::IDENTITY,
            Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            Quat::from_euler(EulerRot::YXZ, 0.7, -0.4, 1.1),
            Quat::from_xyzw(-0.43, -0.43, 0.561, 0.561).normalize(),
        ];
        let scales = [
            Vec3::ONE,
            Vec3::new(8.5, 1.5, 20.5),
            Vec3::new(0.25, 10.0, 0.5),
            Vec3::new(0.275, 2.0, 0.5),
            Vec3::new(16.5, 0.5, 27.5),
            Vec3::new(2.0, 2.0, 2.0),
        ];
        for rotation in rotations {
            for scale in scales {
                let mut collider =
                    brick_collider_for_shape(components::BrickShape::Cylinder);
                collider.set_scale(scale, 32);
                let actual = collider.aabb(Vec3::ZERO, rotation);
                let hx = CYLINDER_HALF_HEIGHT * scale.x;
                let ry = CYLINDER_RADIUS * scale.y;
                let rz = CYLINDER_RADIUS * scale.z;
                let inv = rotation.inverse();
                let mut mn = Vec3::ZERO;
                let mut mx = Vec3::ZERO;
                for (i, axis) in [Vec3::X, Vec3::Y, Vec3::Z].iter().enumerate() {
                    let u = inv * *axis;
                    let h = hx * u.x.abs()
                        + ((ry * u.y) * (ry * u.y) + (rz * u.z) * (rz * u.z)).sqrt();
                    mn[i] = -h;
                    mx[i] = h;
                }
                let tolerance = 0.03 * (hx + ry + rz).max(0.28);
                assert!(
                    (actual.min - mn).length() <= tolerance
                        && (actual.max - mx).length() <= tolerance,
                    "cylinder collider must match visual bounds for scale {:?} rotation {:?}: actual min {:?} max {:?}, expected min {:?} max {:?}",
                    scale,
                    rotation,
                    actual.min,
                    actual.max,
                    mn,
                    mx
                );
            }
        }
    }

    #[test]
    fn brick_shape_serialization_round_trips() {
        for shape in [
            components::BrickShape::Block,
            components::BrickShape::Sphere,
            components::BrickShape::Cylinder,
            components::BrickShape::Wedge,
            components::BrickShape::CornerWedge,
        ] {
            assert_eq!(
                components::BrickShape::from_u8(shape.to_u8()),
                Some(shape)
            );
            assert_eq!(
                components::BrickShape::from_name(shape.display_name()),
                Some(shape)
            );
        }
        assert_eq!(components::BrickShape::from_name("Ball"), Some(components::BrickShape::Sphere));
        assert_eq!(components::BrickShape::from_name("Cube"), Some(components::BrickShape::Block));
        assert_eq!(components::BrickShape::from_u8(42), None);
    }

    #[test]
    fn brick_material_defaults_to_smooth_plastic() {
        assert_eq!(
            components::BrickMaterial::default(),
            components::BrickMaterial::SmoothPlastic
        );
        assert_eq!(
            components::BrickMaterial::from_u8(
                components::BrickMaterial::Metal.to_u8()
            ),
            Some(components::BrickMaterial::Metal)
        );
        assert_eq!(
            components::BrickMaterial::from_name(
                components::BrickMaterial::SmoothPlastic.display_name()
            ),
            Some(components::BrickMaterial::SmoothPlastic)
        );
        assert_eq!(components::BrickMaterial::from_u8(42), None);
        assert_eq!(components::BrickMaterial::from_name("Rust"), None);
    }

    #[test]
    fn albedo_desaturation_keeps_luminance_detail_only() {
        use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
        let mut image = Image::new(
            Extent3d { width: 2, height: 1, depth_or_array_layers: 1 },
            TextureDimension::D2,
            vec![200, 100, 50, 200, 100, 50, 25, 128],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        desaturate_albedo(&mut image);
        let data = image.data.as_ref().expect("albedo must keep its data");
        assert_eq!(data.len(), 8);
        assert_eq!(&data[0..3], &[255, 255, 255]);
        assert_eq!(data[3], 200);
        assert_eq!(&data[4..7], &[170, 170, 170]);
        assert_eq!(data[7], 128);
    }

    #[test]
    fn every_wired_surface_file_exists_on_disk() {
        for (folder, prefix, extension, maps) in [
            ("metal", "Metal", "jpg", &["Normal", "Roughness", "Metalness", "AmbientOcclusion"][..]),
            ("rock", "Rock", "png", &["Color", "Normal", "Roughness", "Metalness", "AmbientOcclusion"][..]),
            ("sand", "Sand", "png", &["Color", "Normal", "Roughness", "AmbientOcclusion"][..]),
            ("snow", "Snow", "png", &["Color", "Normal", "Roughness", "AmbientOcclusion"][..]),
            ("wood", "WoodPlanks", "png", &["Color", "Normal", "Roughness", "AmbientOcclusion"][..]),
            ("grass", "Grass", "jpg", &["Color", "Normal", "Roughness", "AmbientOcclusion"][..]),
            ("brick", "Brick", "jpg", &["Color", "Normal", "Roughness", "AmbientOcclusion"][..]),
        ] {
            for map in maps {
                let path = format!("assets/content/game/materials/{folder}/{prefix}{map}.{extension}");
                assert!(
                    std::path::Path::new(&path).exists(),
                    "missing surface file {path}"
                );
            }
        }
    }

    #[test]
    fn smooth_plastic_keeps_satin_finish_without_maps() {
        let base = surface_base_material(
            components::BrickMaterial::SmoothPlastic,
            None,
            Color::srgb(0.84, 0.24, 0.16),
        );
        assert_eq!(base.metallic, BRICK_METALLIC);
        assert_eq!(base.perceptual_roughness, BRICK_PERCEPTUAL_ROUGHNESS);
        assert!(base.normal_map_texture.is_none());
        assert!(base.metallic_roughness_texture.is_none());
        assert!(base.occlusion_texture.is_none());
    }

    #[test]
    fn mapped_surfaces_drive_pbr_from_library_maps() {
        let mut library = SurfaceLibrary::default();
        library.surfaces.insert(
            components::BrickMaterial::Metal,
            SurfaceMaps {
                folder: "metal",
                extension: "jpg",
                color: None,
                normal: Some(Handle::default()),
                roughness: Some(Handle::default()),
                metallic: Some(Handle::default()),
                occlusion: Some(Handle::default()),
                merged: Handle::default(),
                merged_ready: false,
            },
        );
        let metal = surface_base_material(
            components::BrickMaterial::Metal,
            Some(&library),
            Color::srgb(0.5, 0.5, 0.5),
        );
        assert_eq!(metal.metallic, MAPPED_METALLIC);
        assert_eq!(metal.perceptual_roughness, MAPPED_PERCEPTUAL_ROUGHNESS);
        assert!(metal.base_color_texture.is_none());
        assert!(metal.normal_map_texture.is_some());
        assert!(metal.metallic_roughness_texture.is_some());
        assert!(metal.occlusion_texture.is_some());
        let rock = surface_base_material(
            components::BrickMaterial::Rock,
            Some(&library),
            Color::srgb(0.5, 0.5, 0.5),
        );
        assert!(rock.base_color_texture.is_none());
        assert!(rock.normal_map_texture.is_none());
        let unmapped = surface_base_material(
            components::BrickMaterial::Metal,
            None,
            Color::srgb(0.5, 0.5, 0.5),
        );
        assert_eq!(unmapped.metallic, MAPPED_METALLIC);
        assert!(unmapped.normal_map_texture.is_none());
    }

    #[test]
    fn mapped_surfaces_render_fewer_bigger_features() {
        assert!(SURFACE_UV_SCALE < 1.0);
        for surface in [
            components::BrickMaterial::Metal,
            components::BrickMaterial::Rock,
            components::BrickMaterial::Sand,
            components::BrickMaterial::Snow,
            components::BrickMaterial::WoodPlanks,
            components::BrickMaterial::Grass,
            components::BrickMaterial::Brick,
        ] {
            let material = surface_base_material(surface, None, Color::srgb(0.5, 0.5, 0.5));
            assert_eq!(
                material.uv_transform.transform_vector2(Vec2::ONE),
                Vec2::splat(SURFACE_UV_SCALE)
            );
        }
    }

    #[test]
    fn brick_meshes_carry_uvs_and_tangents_for_material_maps() {
        for mesh in [
            block_brick_mesh(Vec3::ONE),
            block_brick_mesh(Vec3::new(2.5, 1.0, 1.5)),
            wedge_brick_mesh(),
            corner_wedge_brick_mesh(),
            cylinder_brick_mesh(),
            sphere_brick_mesh(),
        ] {
            assert!(
                mesh.attribute(Mesh::ATTRIBUTE_UV_0).is_some(),
                "brick meshes need UVs for material maps"
            );
            assert!(
                mesh.attribute(Mesh::ATTRIBUTE_TANGENT).is_some(),
                "brick meshes need tangents for normal maps"
            );
        }
    }

    #[test]
    fn resized_wedge_uvs_measure_distance_along_each_face() {
        let mut cache = BrickMaterialCache::default();
        let mut meshes = Assets::<Mesh>::default();
        let scale = Vec3::new(4.0, 3.0, 7.0);
        for shape in [components::BrickShape::Wedge, components::BrickShape::CornerWedge] {
            let handle = brick_mesh_for_scale(&mut cache, &mut meshes, shape, scale);
            let mesh = meshes.get(&handle).unwrap();
            let Some(VertexAttributeValues::Float32x3(positions)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
                panic!("expected mesh positions");
            };
            let Some(VertexAttributeValues::Float32x2(uvs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else {
                panic!("expected surface UVs");
            };
            let indices = mesh.indices().unwrap().iter().collect::<Vec<_>>();
            for triangle in indices.chunks_exact(3) {
                for (&a, &b) in triangle.iter().zip(triangle.iter().cycle().skip(1)) {
                    let edge = (Vec3::from(positions[b]) - Vec3::from(positions[a])) * scale;
                    let uv_edge = Vec2::from(uvs[b]) - Vec2::from(uvs[a]);
                    assert!((edge.length() - uv_edge.length() * BRICK_UV_WORLD_SIZE).abs() < 1e-5);
                }
            }
        }
    }

    #[test]
    fn sphere_uvs_tile_equally_on_all_faces_as_it_resizes() {
        let mut cache = BrickMaterialCache::default();
        let mut meshes = Assets::<Mesh>::default();
        for scale in [1.0, 8.0] {
            let handle = brick_mesh_for_scale(&mut cache, &mut meshes, components::BrickShape::Sphere, Vec3::splat(scale));
            let mesh = meshes.get(&handle).unwrap();
            let Some(VertexAttributeValues::Float32x2(surface)) = mesh.attribute(Mesh::ATTRIBUTE_UV_0) else {
                panic!("expected surface UVs");
            };
            let Some(VertexAttributeValues::Float32x2(studs)) = mesh.attribute(Mesh::ATTRIBUTE_UV_1) else {
                panic!("expected stud UVs");
            };
            let arc = std::f32::consts::FRAC_PI_2 * 0.28 * scale;
            for (surface, studs) in surface.chunks_exact(surface.len() / 6).zip(studs.chunks_exact(studs.len() / 6)) {
                assert_eq!(surface[0], [0.0; 2]);
                assert_eq!(studs[0], [0.0; 2]);
                assert!(Vec2::from(*surface.last().unwrap()).abs_diff_eq(Vec2::splat(arc / BRICK_UV_WORLD_SIZE), 1e-5));
                assert_eq!(*studs.last().unwrap(), [(arc / 0.28).round(); 2]);
            }
        }
    }

    #[test]
    fn metal_merge_packs_occlusion_roughness_metallic_channels() {
        use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
        let mut app = App::new();
        app.init_resource::<Assets<Image>>();
        let (rough, metallic, occlusion, merged) = app
            .world_mut()
            .run_system_once(|mut images: ResMut<Assets<Image>>| {
                let make = |pixel: [u8; 4]| {
                    Image::new(
                        Extent3d {
                            width: 2,
                            height: 2,
                            depth_or_array_layers: 1,
                        },
                        TextureDimension::D2,
                        [pixel, pixel, pixel, pixel].concat(),
                        TextureFormat::Rgba8Unorm,
                        RenderAssetUsages::default(),
                    )
                };
                let rough = images.add(make([10, 77, 10, 255]));
                let metallic = images.add(make([10, 10, 199, 255]));
                let occlusion = images.add(make([144, 10, 10, 255]));
                let merged = images.add(Image::new(
                    Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                    TextureDimension::D2,
                    vec![255u8, 102, 255, 255],
                    TextureFormat::Rgba8Unorm,
                    RenderAssetUsages::default(),
                ));
                (rough, metallic, occlusion, merged)
            })
            .unwrap();
        app.world_mut().insert_resource({
            let mut library = SurfaceLibrary::default();
            library.surfaces.insert(
                components::BrickMaterial::Metal,
                SurfaceMaps {
                    folder: "metal",
                    extension: "jpg",
                    color: None,
                    normal: None,
                    roughness: Some(rough),
                    metallic: Some(metallic),
                    occlusion: Some(occlusion),
                    merged: merged.clone(),
                    merged_ready: false,
                },
            );
            library
        });
        app.add_systems(Update, merge_surface_maps);
        app.update();
        let images = app.world().resource::<Assets<Image>>();
        let merged_image = images.get(&merged).expect("merged map must exist");
        assert_eq!(merged_image.texture_descriptor.size.width, 2);
        assert_eq!(merged_image.texture_descriptor.size.height, 2);
        assert_eq!(merged_image.texture_descriptor.mip_level_count, 2);
        let data = merged_image.data.as_ref().expect("merged map must have data");
        assert_eq!(data.len(), 2 * 2 * 4 + 4);
        for pixel in data[..2 * 2 * 4].chunks_exact(4) {
            assert_eq!(pixel, &[144, 77, 199, 255]);
        }
    }

    #[test]
    fn material_cache_separates_surfaces_sharing_a_color() {
        use crate::common::game::bricks::studs::{ShadowOpacityExtension, StudsAssets, StudsExtension};
        let mut app = App::new();
        app.init_resource::<Assets<ExtendedMaterial<StandardMaterial, StudsExtension>>>();
        app.init_resource::<Assets<ExtendedMaterial<StandardMaterial, ShadowOpacityExtension>>>();
        let color = Color::srgb(0.5, 0.5, 0.5);
        let (plastic, metal, plastic_again) = app
            .world_mut()
            .run_system_once(
                move |mut cache: Local<BrickMaterialCache>,
                 mut studs_materials: ResMut<
                    Assets<ExtendedMaterial<StandardMaterial, StudsExtension>>,
                >,
                 mut plain_materials: ResMut<
                    Assets<ExtendedMaterial<StandardMaterial, ShadowOpacityExtension>>,
                >| {
                    let studs_assets = StudsAssets {
                        stud: Handle::default(),
                        inlet: Handle::default(),
                    };
                    let plastic = studs_material_for_color(
                        &mut cache,
                        &mut studs_materials,
                        &studs_assets,
                        None,
                        components::BrickMaterial::SmoothPlastic,
                        color,
                        0,
                    );
                    let metal = studs_material_for_color(
                        &mut cache,
                        &mut studs_materials,
                        &studs_assets,
                        None,
                        components::BrickMaterial::Metal,
                        color,
                        0,
                    );
                    let plastic_again = studs_material_for_color(
                        &mut cache,
                        &mut studs_materials,
                        &studs_assets,
                        None,
                        components::BrickMaterial::SmoothPlastic,
                        color,
                        0,
                    );
                    let plain_metal = plain_material_for_color(
                        &mut cache,
                        &mut plain_materials,
                        None,
                        components::BrickMaterial::Metal,
                        color,
                    );
                    let plain_plastic = plain_material_for_color(
                        &mut cache,
                        &mut plain_materials,
                        None,
                        components::BrickMaterial::SmoothPlastic,
                        color,
                    );
                    assert_ne!(plain_metal, plain_plastic);
                    (plastic, metal, plastic_again)
                },
            )
            .unwrap();
        assert_ne!(plastic, metal);
        assert_eq!(plastic, plastic_again);
    }
