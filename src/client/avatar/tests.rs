use crate::client::avatar::*;
use crate::client::player::animation::{
    AvatarLimbKind, AvatarRig, TOOL_ARM_POSE, TOOL_ARM_POSE_OFFSET,
};
use crate::common::core::assets::resolve_asset_path;
use crate::common::net::avatar::{AvatarAppearance, ShopItem};
use bevy::asset::RenderAssetUsages;
use bevy::ecs::system::RunSystemOnce;
use bevy::prelude::*;

    fn must_mesh(bytes: &[u8]) -> Mesh {
        let Some(mesh) = load_hat(bytes) else {
            panic!("hat mesh should load");
        };
        mesh
    }

    fn must_rgba8(img: Image, what: &str) -> Image {
        let Some(out) = to_rgba8(img) else {
            panic!("{what} should normalize");
        };
        out
    }

    fn must_data(img: &Image, what: &str) -> Vec<u8> {
        let Some(data) = img.data.clone() else {
            panic!("{what} should have pixels");
        };
        data
    }

    fn must_decode(bytes: &[u8], what: &str) -> Image {
        let Some(img) = decode_image(bytes) else {
            panic!("{what} should decode");
        };
        img
    }

    fn must_blend(overlay: &Image, base: Color, what: &str) -> Image {
        let Some(img) = blend_over(overlay, base) else {
            panic!("{what} should blend");
        };
        img
    }

    fn must_size(img: &Image, what: &str) -> (u32, u32) {
        let Some(size) = img_size(img) else {
            panic!("{what} should have size");
        };
        size
    }

    #[test]
    fn hat_obj_preserves_avatar_space_coordinates() {
        let obj = b"v 0.0 4.77 0.68\nv 0.0 5.49 0.57\nv 1.0 5.0 0.5\nvt 0.0 0.0\nvt 1.0 0.0\nvt 1.0 1.0\nvn 0.0 0.0 1.0\nusemtl m\ns off\nf 1/1/1 2/2/1 3/3/1\n";
        let mesh = must_mesh(obj);
        let Some(attr) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("hat should have positions");
        };
        let Some(pos) = attr.as_float3() else {
            panic!("positions should be float3");
        };
        let pos = pos.to_vec();
        assert_eq!(pos.len(), 3);
        assert!(pos.iter().any(|p| p[1] > 4.0));
    }

    #[test]
    fn hat_obj_aligns_reversed_triangles_with_authored_normals() {
        let mesh = must_mesh(
            b"v 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\n\
              vn 0 0 1\nf 1//1 2//1 3//1\nf 1//1 4//1 3//1\n",
        );
        let indices: Vec<_> = mesh.indices().unwrap().iter().collect();
        assert_eq!(indices, [0, 1, 2, 3, 5, 4]);
        let normals = mesh.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap();
        assert_eq!(normals.as_float3().unwrap(), &[[0.0, 0.0, 1.0]; 6]);
    }

    #[test]
    fn rgba16_upload_normalizes_to_rgba8() {
        use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
        let mut raw = Vec::new();
        raw.extend_from_slice(&0xFFFFu16.to_le_bytes());
        raw.extend_from_slice(&0x0000u16.to_le_bytes());
        raw.extend_from_slice(&0x0000u16.to_le_bytes());
        raw.extend_from_slice(&0xFFFFu16.to_le_bytes());
        let img = Image::new(
            Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            raw,
            TextureFormat::Rgba16Unorm,
            RenderAssetUsages::default(),
        );
        let out = must_rgba8(img, "16-bit face");
        assert_eq!(out.texture_descriptor.format, TextureFormat::Rgba8UnormSrgb);
        let data = must_data(&out, "normalized face");
        assert_eq!(data, vec![255, 0, 0, 255]);
    }

    #[test]
    fn composite_rejects_non_rgba8_instead_of_panicking() {
        use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
        let raw = vec![0xFFu8, 0xFF, 0, 0, 0, 0, 0, 0];
        let img = Image::new(
            Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            raw,
            TextureFormat::Rgba16Unorm,
            RenderAssetUsages::default(),
        );
        assert!(blend_over(&img, Color::WHITE).is_none());
        assert!(make_image(1, 1, vec![0u8; 8]).is_none());
        assert!(resize_rgba(&vec![0u8; 8], 1, 1, 1, 1).is_none());
    }

    #[test]
    fn normalized_16bit_face_composites_without_panic() {
        use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
        let mut raw = Vec::new();
        raw.extend_from_slice(&0xFFFFu16.to_le_bytes());
        raw.extend_from_slice(&0x0000u16.to_le_bytes());
        raw.extend_from_slice(&0x0000u16.to_le_bytes());
        raw.extend_from_slice(&0xFFFFu16.to_le_bytes());
        let img = Image::new(
            Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            raw,
            TextureFormat::Rgba16Unorm,
            RenderAssetUsages::default(),
        );
        let fixed = must_rgba8(img, "16-bit face");
        let out = must_blend(&fixed, Color::srgb(0.0, 0.0, 1.0), "face");
        let data = must_data(&out, "blended face");
        assert_eq!(data.len(), 4);
        assert!(data[0] > 200);
    }

    #[test]
    fn composite_blends_texture_over_body_color() {
        let overlay = Image::new(
            bevy::render::render_resource::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            bevy::render::render_resource::TextureDimension::D2,
            vec![255, 0, 0, 255],
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        let img = must_blend(&overlay, Color::srgb(0.0, 0.0, 1.0), "overlay");
        let data = must_data(&img, "blended overlay");
        assert_eq!(data.len(), 4);
        assert!(data[0] > 200);
        assert!(data[1] < 50);
        assert!(data[2] < 50);
        assert_eq!(data[3], 255);

        let transparent = Image::new(
            bevy::render::render_resource::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            bevy::render::render_resource::TextureDimension::D2,
            vec![255, 0, 0, 0],
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        let img2 = must_blend(&transparent, Color::srgb(0.0, 0.0, 1.0), "clear overlay");
        let data2 = must_data(&img2, "blended clear");
        assert!(data2[2] > 200);
        assert!(data2[0] < 50);
    }

    #[test]
    fn default_face_path_resolves_under_character_dir() {
        let resolved = resolve_asset_path(DEFAULT_FACE_PATH);
        assert!(resolved.ends_with(std::path::Path::new("content/game/character/def.png")));
    }

    #[test]
    fn flip_swaps_image_rows() {
        let mut img = Image::new(
            bevy::render::render_resource::Extent3d {
                width: 1,
                height: 2,
                depth_or_array_layers: 1,
            },
            bevy::render::render_resource::TextureDimension::D2,
            vec![255, 0, 0, 255, 0, 0, 255, 255],
            bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        flip_y(&mut img);
        let data = must_data(&img, "flipped");
        assert_eq!(&data[0..4], &[0, 0, 255, 255]);
        assert_eq!(&data[4..8], &[255, 0, 0, 255]);
    }

    #[test]
    fn textured_material_ignores_base_tint() {
        let tinted = body_mat(Color::srgb(1.0, 0.0, 0.0), Some(Handle::default()));
        assert_eq!(tinted.base_color, Color::WHITE);
        assert!(tinted.base_color_texture.is_some());
        let plain = body_mat(Color::srgb(1.0, 0.0, 0.0), None);
        assert_eq!(plain.base_color, Color::srgb(1.0, 0.0, 0.0));
        assert!(plain.base_color_texture.is_none());
    }

    fn repo_file(relative: &str) -> Option<Vec<u8>> {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(relative);
        std::fs::read(path).ok()
    }

    #[test]
    fn decodes_real_face_texture() {
        let Some(bytes) = repo_file("assets/content/game/character/def.png") else {
            return;
        };
        let img = must_decode(&bytes, "def.png");
        let (w, h) = must_size(&img, "def.png");
        assert!(w > 0 && h > 0);
        let data = must_data(&img, "def.png");
        assert!(data.len() >= (w * h * 4) as usize);
    }

    #[test]
    fn decodes_real_hat_mesh_and_texture() {
        let Some(obj) = repo_file("../VERTIGO-Website/assets/uploads/shop/hat/1001.obj") else {
            return;
        };
        let mesh = must_mesh(&obj);
        assert!(mesh.count_vertices() > 0);
        assert!(mesh.contains_attribute(Mesh::ATTRIBUTE_UV_0));
        assert!(mesh.indices().is_some());
        if let Some(png) = repo_file("../VERTIGO-Website/assets/uploads/shop/hat/1001.png") {
            let _ = must_decode(&png, "hat png");
        }
    }

    fn run_sync_tool(world: &mut World, arm: Entity) {
        world
            .run_system_once(
                move |mut commands: Commands,
                 store: Res<ClientAvatarStore>,
                 mut mats: ResMut<Assets<StandardMaterial>>,
                 mut holders: Query<(&AvatarAppearance, &mut AvatarVisualState)>| {
                    let (person, mut state) = holders.single_mut().unwrap();
                    let rig = AvatarRig {
                        limbs: AvatarLimbKind::ALL.map(|kind| match kind {
                            AvatarLimbKind::LeftArm => arm,
                            _ => Entity::PLACEHOLDER,
                        }),
                    };
                    sync_tool(person, &rig, &mut state, &store, &mut mats, &mut commands);
                },
            )
            .expect("sync_tool should run");
    }

    #[test]
    fn tool_instance_follows_the_left_arm_with_shop_mesh() {
        let mut world = World::new();
        world.insert_resource(Assets::<StandardMaterial>::default());
        world.insert_resource(ClientAvatarStore::default());
        let mut meshes = Assets::<Mesh>::default();
        let gear = meshes.add(must_mesh(
            b"v 0.0 4.77 0.68\nv 0.0 5.49 0.57\nv 1.0 5.0 0.5\nvt 0.0 0.0\nvt 1.0 0.0\nvt 1.0 1.0\nvn 0.0 0.0 1.0\nusemtl m\ns off\nf 1/1/1 2/2/1 3/3/1\n",
        ));
        world
            .resource_mut::<ClientAvatarStore>()
            .meshes
            .insert(ShopItem::Tool.mesh(1007).unwrap(), gear);
        let arm = world.spawn_empty().id();
        let mut person = AvatarAppearance::for_uid(1);
        person.tool = 1007;
        let holder = world.spawn((person.clone(), AvatarVisualState::default())).id();

        run_sync_tool(&mut world, arm);

        let instance = world
            .get::<AvatarVisualState>(holder)
            .and_then(|state| state.tool)
            .expect("tool instance should register");
        assert_eq!(world.get::<Name>(instance).unwrap().as_str(), "Tool1007");
        let grip = *world.get::<Transform>(instance).unwrap();
        let held_position = AvatarLimbKind::LeftArm.pivot() + TOOL_ARM_POSE_OFFSET;
        let held = Transform::from_translation(held_position)
            .with_rotation(Quat::from_rotation_x(TOOL_ARM_POSE.x))
            .mul_transform(grip);
        assert!(held.translation.distance(Vec3::Z * 0.102) < 0.001);
        assert!((held.rotation * Vec3::Y).distance(Vec3::Y) < 0.001);
        assert!(
            world
                .get::<Children>(arm)
                .is_some_and(|kids| kids.iter().any(|kid| kid == instance)),
            "tool instance should be parented to the animated arm"
        );
        let mesh_child = world
            .get::<Children>(instance)
            .and_then(|kids| kids.iter().next())
            .expect("mesh should live inside the tool instance");
        assert!(world.get::<Mesh3d>(mesh_child).is_some());
        assert!(world.get::<MeshMaterial3d<StandardMaterial>>(mesh_child).is_some());

        let texture = Assets::<Image>::default().add(
            make_image(1, 1, vec![255, 255, 255, 128]).unwrap(),
        );
        world.resource_mut::<ClientAvatarStore>().textures.insert(
            ShopItem::Tool.texture(1007).unwrap(),
            AvatarTexture { image: texture.clone(), alpha_mode: AlphaMode::Blend },
        );
        run_sync_tool(&mut world, arm);
        assert_eq!(world.get::<AvatarVisualState>(holder).unwrap().tool, Some(instance));
        let material = world.get::<MeshMaterial3d<StandardMaterial>>(mesh_child).unwrap();
        let material = world.resource::<Assets<StandardMaterial>>().get(&material.0).unwrap();
        assert_eq!(material.base_color_texture.as_ref(), Some(&texture));
        assert_eq!(material.alpha_mode, AlphaMode::Blend);

        world.get_mut::<AvatarVisualState>(holder).unwrap().applied = Some(person);
        world.get_mut::<AvatarAppearance>(holder).unwrap().tool = 0;
        run_sync_tool(&mut world, arm);

        assert!(
            world
                .get::<AvatarVisualState>(holder)
                .is_some_and(|state| state.tool.is_none()),
            "unequipped tool should unregister"
        );
        assert!(world.get_entity(instance).is_err());
        assert!(world.get_entity(mesh_child).is_err());
    }

    #[test]
    fn alpha_mode_is_opaque_for_fully_opaque_texture() {
        let img = make_image(1, 1, vec![255, 0, 0, 255]).expect("image");
        assert_eq!(image_alpha_mode(&img), AlphaMode::Opaque);
    }

    #[test]
    fn alpha_mode_masks_cutout_texture() {
        let img = make_image(2, 1, vec![255, 0, 0, 255, 0, 255, 0, 0]).expect("image");
        assert_eq!(image_alpha_mode(&img), AlphaMode::Mask(0.5));
    }

    #[test]
    fn alpha_mode_keeps_depth_writes_for_antialiased_cutouts() {
        let pixels = [255, 195, 0, 255, 79, 0].map(|alpha| [255, 255, 255, alpha]);
        let img = make_image(3, 2, pixels.concat()).expect("image");
        assert_eq!(image_alpha_mode(&img), AlphaMode::AlphaToCoverage);
    }

    #[test]
    fn alpha_mode_keeps_depth_writes_for_cutouts_with_stray_atlas_alpha() {
        let mut pixels = [255, 195, 0].map(|alpha| [255, 255, 255, alpha]).repeat(100);
        pixels[0][3] = 233;
        let img = make_image(3, 100, pixels.concat()).expect("image");
        assert_eq!(image_alpha_mode(&img), AlphaMode::AlphaToCoverage);
    }

    #[test]
    fn alpha_mode_blends_translucent_regions_in_a_cutout_texture() {
        let pixels = [255, 195, 128, 79, 0].map(|alpha| [255, 255, 255, alpha]);
        let img = make_image(5, 1, pixels.concat()).expect("image");
        assert_eq!(image_alpha_mode(&img), AlphaMode::Blend);
    }

    #[test]
    fn alpha_mode_blends_translucent_texture() {
        let img = make_image(1, 1, vec![255, 0, 0, 128]).expect("image");
        assert_eq!(image_alpha_mode(&img), AlphaMode::Blend);
    }

    #[test]
    fn accessory_without_a_texture_uses_an_opaque_material() {
        let mut store = ClientAvatarStore::default();
        store.meshes.insert(ShopItem::Hat.mesh(16).unwrap(), Handle::default());
        let material = store.accessory(ShopItem::Hat, 16).unwrap().material();
        assert_eq!(material.alpha_mode, AlphaMode::Opaque);
        assert!(material.base_color_texture.is_none());
        assert!(material.double_sided);
        assert!(material.cull_mode.is_none());
    }

    fn ingest_texture(store: &mut ClientAvatarStore, key: &str, bytes: &[u8]) {
        let mut images = Assets::<Image>::default();
        let mut meshes = Assets::<Mesh>::default();
        ingest_bytes(store, &mut images, &mut meshes, key, bytes);
    }

    #[test]
    fn ingested_opaque_texture_records_opaque_mode() {
        let Some(bytes) = repo_file("test/ex2/16.png") else {
            return;
        };
        let mut store = ClientAvatarStore::default();
        ingest_texture(&mut store, "texture:hat:16", &bytes);
        assert_eq!(store.texture(ShopItem::Hat, 16).unwrap().alpha_mode, AlphaMode::Opaque);
    }

    #[test]
    fn ingested_translucent_texture_records_blend_mode() {
        let Some(bytes) = repo_file("test/ex1/20.png") else {
            return;
        };
        let mut store = ClientAvatarStore::default();
        ingest_texture(&mut store, "texture:hat:20", &bytes);
        assert_eq!(store.texture(ShopItem::Hat, 20).unwrap().alpha_mode, AlphaMode::Blend);
    }

    #[test]
    fn hat_material_applies_recorded_texture_alpha_mode() {
        use crate::client::player::animation::AvatarRig;
        let mut world = World::new();
        world.insert_resource(Assets::<StandardMaterial>::default());
        world.insert_resource(Assets::<Image>::default());
        world.insert_resource(ClientAvatarStore::default());
        let mut meshes = Assets::<Mesh>::default();
        let hat_mesh = meshes.add(must_mesh(
            b"v 0.0 4.77 0.68\nv 0.0 5.49 0.57\nv 1.0 5.0 0.5\nvt 0.0 0.0\nvt 1.0 0.0\nvt 1.0 1.0\nvn 0.0 0.0 1.0\nusemtl m\ns off\nf 1/1/1 2/2/1 3/3/1\n",
        ));
        world
            .resource_mut::<ClientAvatarStore>()
            .meshes
            .insert(ShopItem::Hat.mesh(16).unwrap(), hat_mesh);
        let rig = AvatarRig {
            limbs: std::array::from_fn(|_| world.spawn_empty().id()),
        };
        let mut person = AvatarAppearance::for_uid(1);
        person.hat1 = 16;
        let holder = world.spawn((person.clone(), AvatarVisualState::default())).id();

        world
            .run_system_once(
                move |mut commands: Commands,
                 mut store: ResMut<ClientAvatarStore>,
                 mut mats: ResMut<Assets<StandardMaterial>>,
                 mut images: ResMut<Assets<Image>>,
                 mut holders: Query<(&AvatarAppearance, &mut AvatarVisualState)>| {
                    let key = ShopItem::Hat.texture(16).unwrap();
                    let img = make_image(1, 1, vec![255, 255, 255, 255]).expect("image");
                    store.textures.insert(key, AvatarTexture {
                        image: images.add(img),
                        alpha_mode: AlphaMode::Mask(0.5),
                    });
                    let (person, mut state) = holders.single_mut().unwrap();
                    sync_hats(person, &mut state, &rig, &store, &mut mats, &mut commands);
                },
            )
            .expect("sync_hats should run");

        let state = world
            .get::<AvatarVisualState>(holder)
            .expect("visual state");
        let hat = state.hats.first().expect("hat should spawn").visual;
        let mat_handle = world
            .get::<MeshMaterial3d<StandardMaterial>>(hat)
            .expect("hat should have a material")
            .0
            .clone();
        let mat = world
            .resource::<Assets<StandardMaterial>>()
            .get(&mat_handle)
            .expect("material asset");
        assert_eq!(mat.alpha_mode, AlphaMode::Mask(0.5));
        assert!(mat.base_color_texture.is_some());
    }

#[test]
fn torso_composite_updates_when_second_clothing_layer_arrives() {
    let mut store = ClientAvatarStore::default();
    let mut images = Assets::<Image>::default();
    let person = AvatarAppearance { pants: 12, shirt: 13, ..AvatarAppearance::for_uid(1) };
    let pants = make_image(1, 1, vec![0, 0, 255, 255]).unwrap();
    store.textures.insert(ShopItem::Pants.texture(12).unwrap(), AvatarTexture {
        image: images.add(pants),
        alpha_mode: AlphaMode::Opaque,
    });
    let first = build_skins(&person, &mut store, &mut images);
    let first = first.torso_texture().unwrap();
    assert_eq!(images.get(first).unwrap().data.as_deref(), Some([0, 0, 255, 255].as_slice()));

    let shirt = make_image(1, 1, vec![255, 0, 0, 255]).unwrap();
    store.textures.insert(ShopItem::Shirt.texture(13).unwrap(), AvatarTexture {
        image: images.add(shirt),
        alpha_mode: AlphaMode::Opaque,
    });
    let updated = build_skins(&person, &mut store, &mut images);
    let updated = updated.torso_texture().unwrap();
    assert_ne!(first, updated);
    assert_eq!(images.get(updated).unwrap().data.as_deref(), Some([255, 0, 0, 255].as_slice()));
    assert_eq!(build_skins(&person, &mut store, &mut images).torso_texture(), Some(updated));
}
