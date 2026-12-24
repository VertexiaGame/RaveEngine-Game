use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiTextureHandle, egui::TextureId};

#[derive(Resource)]
pub struct StudioUiAssets {
    pub move_icon: Handle<Image>,
    pub rotate_icon: Handle<Image>,
    pub scale_icon: Handle<Image>,
    pub add_icon: Handle<Image>,
    pub workspace_icon: Handle<Image>,
    pub brick_icon: Handle<Image>,
    pub tool_icon: Handle<Image>,
    pub starter_pack_icon: Handle<Image>,
    pub click_detector_icon: Handle<Image>,
    pub drag_detector_icon: Handle<Image>,
    pub players_icon: Handle<Image>,
    pub lighting_icon: Handle<Image>,
    pub thumb_empty: Handle<Image>,
    pub thumb_baseplate: Handle<Image>,
    pub play_icon: Handle<Image>,
    pub playc_icon: Handle<Image>,
    pub stopp_icon: Handle<Image>,
    pub script_icon: Handle<Image>,
    pub localscript_icon: Handle<Image>,
    pub modulescript_icon: Handle<Image>,
    pub image_icon: Handle<Image>,
    pub mesh_icon: Handle<Image>,
    pub texture_icon: Handle<Image>,
    pub sound_icon: Handle<Image>,
}

#[derive(Resource, Default)]
pub struct StudioUiTextureIds {
    pub move_tex: Option<TextureId>,
    pub rotate_tex: Option<TextureId>,
    pub scale_tex: Option<TextureId>,
    pub add_tex: Option<TextureId>,
    pub workspace_tex: Option<TextureId>,
    pub brick_tex: Option<TextureId>,
    pub tool_tex: Option<TextureId>,
    pub starter_pack_tex: Option<TextureId>,
    pub click_detector_tex: Option<TextureId>,
    pub drag_detector_tex: Option<TextureId>,
    pub players_tex: Option<TextureId>,
    pub lighting_tex: Option<TextureId>,
    pub thumb_empty_tex: Option<TextureId>,
    pub thumb_baseplate_tex: Option<TextureId>,
    pub play_tex: Option<TextureId>,
    pub playc_tex: Option<TextureId>,
    pub stopp_tex: Option<TextureId>,
    pub script_tex: Option<TextureId>,
    pub localscript_tex: Option<TextureId>,
    pub modulescript_tex: Option<TextureId>,
    pub image_tex: Option<TextureId>,
    pub mesh_tex: Option<TextureId>,
    pub texture_tex: Option<TextureId>,
    pub sound_tex: Option<TextureId>,
}

fn load_icon_image(path: &str, images: &mut Assets<Image>) -> Handle<Image> {
    let bytes =
        std::fs::read(crate::common::core::assets::resolve_asset_path(path)).unwrap_or_default();
    if bytes.is_empty() {
        return Handle::default();
    }

    let mut image = Image::from_buffer(
        &bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::all(),
        true,
        ImageSampler::Default,
        RenderAssetUsages::default(),
    )
    .ok();

    if image.is_none() {
        image = Image::from_buffer(
            &bytes,
            ImageType::Extension("jpg"),
            CompressedImageFormats::all(),
            true,
            ImageSampler::Default,
            RenderAssetUsages::default(),
        )
        .ok();
    }

    let mut final_image = image.unwrap_or_else(|| Image::default());

    let format = final_image.texture_descriptor.format;
    if format == bevy::render::render_resource::TextureFormat::Rgba8UnormSrgb
        || format == bevy::render::render_resource::TextureFormat::Rgba8Unorm
    {
        if let Some(ref mut data) = final_image.data {
            for chunk in data.chunks_exact_mut(4) {
                let a = chunk[3] as f32 / 255.0;
                chunk[0] = (chunk[0] as f32 * a) as u8;
                chunk[1] = (chunk[1] as f32 * a) as u8;
                chunk[2] = (chunk[2] as f32 * a) as u8;
            }
        }
    }

    final_image.sampler = ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::ClampToEdge,
        address_mode_v: bevy::image::ImageAddressMode::ClampToEdge,
        mag_filter: bevy::image::ImageFilterMode::Linear,
        min_filter: bevy::image::ImageFilterMode::Linear,
        ..default()
    });

    images.add(final_image)
}

pub fn setup_ui_assets(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let move_icon = load_icon_image("content/studio/icons/Tools/Move.png", &mut images);
    let rotate_icon = load_icon_image("content/studio/icons/Tools/Rotate.png", &mut images);
    let scale_icon = load_icon_image("content/studio/icons/Tools/Scale.png", &mut images);
    let add_icon = load_icon_image("content/studio/icons/Tools/Add.png", &mut images);
    let workspace_icon = load_icon_image("content/studio/icons/Items/workspace.png", &mut images);
    let brick_icon = load_icon_image("content/studio/icons/Items/brick.png", &mut images);
    let tool_icon = load_icon_image("content/studio/icons/Items/tool.png", &mut images);
    let starter_pack_icon = load_icon_image("content/studio/icons/Items/starterpack.png", &mut images);
    let click_detector_icon = load_icon_image("content/studio/icons/Items/clickdetector.png", &mut images);
    let drag_detector_icon = load_icon_image("content/studio/icons/Items/dragdetector.png", &mut images);
    let players_icon = load_icon_image("content/studio/icons/Items/players.png", &mut images);
    let lighting_icon = load_icon_image("content/studio/icons/Items/lighting.png", &mut images);
    let thumb_empty = load_icon_image("content/studio/thumb/empty.png", &mut images);
    let thumb_baseplate = load_icon_image("content/studio/thumb/baseplate.png", &mut images);
    let play_icon = load_icon_image("content/studio/icons/Tools/play.png", &mut images);
    let playc_icon = load_icon_image("content/studio/icons/Tools/playc.png", &mut images);
    let stopp_icon = load_icon_image("content/studio/icons/Tools/stopp.png", &mut images);
    let script_icon = load_icon_image("content/studio/icons/Items/script.png", &mut images);
    let localscript_icon =
        load_icon_image("content/studio/icons/Items/localscript.png", &mut images);
    let mut modulescript_icon =
        load_icon_image("content/studio/icons/Items/modulescript.png", &mut images);
    if modulescript_icon == Handle::default() {
        modulescript_icon = script_icon.clone();
    }
    let image_icon = load_icon_image("content/studio/icons/Items/image.png", &mut images);
    let mut mesh_icon = load_icon_image("content/studio/icons/Items/mesh.png", &mut images);
    if mesh_icon == Handle::default() {
        mesh_icon = image_icon.clone();
    }
    let mut texture_icon = load_icon_image("content/studio/icons/Items/texture.png", &mut images);
    if texture_icon == Handle::default() {
        texture_icon = image_icon.clone();
    }
    let mut sound_icon = load_icon_image("content/studio/icons/Items/sound.png", &mut images);
    if sound_icon == Handle::default() {
        sound_icon = image_icon.clone();
    }

    commands.insert_resource(StudioUiAssets {
        move_icon,
        rotate_icon,
        scale_icon,
        add_icon,
        workspace_icon,
        brick_icon,
        tool_icon,
        starter_pack_icon,
        click_detector_icon,
        drag_detector_icon,
        players_icon,
        lighting_icon,
        thumb_empty,
        thumb_baseplate,
        play_icon,
        playc_icon,
        stopp_icon,
        script_icon,
        localscript_icon,
        modulescript_icon,
        image_icon,
        mesh_icon,
        texture_icon,
        sound_icon,
    });
}

#[derive(Clone, Copy)]
#[cfg_attr(test, derive(Default))]
pub(super) struct StudioTextures {
    pub thumb_empty_tex: TextureId,
    pub thumb_baseplate_tex: TextureId,
    pub move_tex: TextureId,
    pub rotate_tex: TextureId,
    pub scale_tex: TextureId,
    pub add_tex: TextureId,
    pub workspace_tex: TextureId,
    pub brick_tex: TextureId,
    pub tool_tex: TextureId,
    pub starter_pack_tex: TextureId,
    pub click_detector_tex: TextureId,
    pub drag_detector_tex: TextureId,
    pub players_tex: TextureId,
    pub lighting_tex: TextureId,
    pub play_tex: TextureId,
    pub playc_tex: TextureId,
    pub stopp_tex: TextureId,
    pub script_tex: TextureId,
    pub localscript_tex: TextureId,
    pub modulescript_tex: TextureId,
    pub image_tex: TextureId,
    pub mesh_tex: TextureId,
    pub texture_tex: TextureId,
    pub sound_tex: TextureId,
}

impl StudioTextures {
    pub(super) fn detector(&self, drag: bool) -> TextureId {
        if drag { self.drag_detector_tex } else { self.click_detector_tex }
    }
}

impl StudioUiTextureIds {
    pub(super) fn register(
        &mut self,
        contexts: &mut EguiContexts,
        assets: &StudioUiAssets,
    ) -> StudioTextures {
        let mut texture = |id: &mut Option<TextureId>, handle: &Handle<Image>| {
            *id.get_or_insert_with(|| contexts.add_image(EguiTextureHandle::Strong(handle.clone())))
        };
        StudioTextures {
            thumb_empty_tex: texture(&mut self.thumb_empty_tex, &assets.thumb_empty),
            thumb_baseplate_tex: texture(&mut self.thumb_baseplate_tex, &assets.thumb_baseplate),
            move_tex: texture(&mut self.move_tex, &assets.move_icon),
            rotate_tex: texture(&mut self.rotate_tex, &assets.rotate_icon),
            scale_tex: texture(&mut self.scale_tex, &assets.scale_icon),
            add_tex: texture(&mut self.add_tex, &assets.add_icon),
            workspace_tex: texture(&mut self.workspace_tex, &assets.workspace_icon),
            brick_tex: texture(&mut self.brick_tex, &assets.brick_icon),
            tool_tex: texture(&mut self.tool_tex, &assets.tool_icon),
            starter_pack_tex: texture(&mut self.starter_pack_tex, &assets.starter_pack_icon),
            click_detector_tex: texture(&mut self.click_detector_tex, &assets.click_detector_icon),
            drag_detector_tex: texture(&mut self.drag_detector_tex, &assets.drag_detector_icon),
            players_tex: texture(&mut self.players_tex, &assets.players_icon),
            lighting_tex: texture(&mut self.lighting_tex, &assets.lighting_icon),
            play_tex: texture(&mut self.play_tex, &assets.play_icon),
            playc_tex: texture(&mut self.playc_tex, &assets.playc_icon),
            stopp_tex: texture(&mut self.stopp_tex, &assets.stopp_icon),
            script_tex: texture(&mut self.script_tex, &assets.script_icon),
            localscript_tex: texture(&mut self.localscript_tex, &assets.localscript_icon),
            modulescript_tex: texture(&mut self.modulescript_tex, &assets.modulescript_icon),
            image_tex: texture(&mut self.image_tex, &assets.image_icon),
            mesh_tex: texture(&mut self.mesh_tex, &assets.mesh_icon),
            texture_tex: texture(&mut self.texture_tex, &assets.texture_icon),
            sound_tex: texture(&mut self.sound_tex, &assets.sound_icon),
        }
    }
}
