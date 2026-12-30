use super::chat_container::ChatPanelState;
use super::main_menu::{MainMenuState, prepare_icon};
use super::visuals::{HUD_GAP, HUD_INSET, hud_icon_button, ui_scale};
use bevy::prelude::*;
use bevy_egui::{EguiContexts, egui};

#[derive(Resource, Default)]
pub struct ChatboxState {
    pub text: String,
    pub cooldown_until: f64,
}

#[derive(Default)]
pub struct ChatboxTextures {
    pub menu_handle: Option<Handle<Image>>,
    pub chat_handle: Option<Handle<Image>>,
    pub menu_tex: Option<egui::TextureId>,
    pub chat_tex: Option<egui::TextureId>,
}

pub fn draw_chatbox(
    mut contexts: EguiContexts,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut textures: Local<ChatboxTextures>,
    time: Res<Time>,
    mut visibility: ResMut<ChatPanelState>,
    mut menu: ResMut<MainMenuState>,
) {
    let menu_handle = textures
        .menu_handle
        .get_or_insert_with(|| asset_server.load("content/game/ui/stuff/menu.png"))
        .clone();
    let chat_handle = textures
        .chat_handle
        .get_or_insert_with(|| asset_server.load("content/game/ui/stuff/chat.png"))
        .clone();

    prepare_icon(&menu_handle, &mut images);
    prepare_icon(&chat_handle, &mut images);

    let menu_tex = if let Some(tex) = textures.menu_tex {
        tex
    } else {
        let tex = contexts.add_image(bevy_egui::EguiTextureHandle::Strong(menu_handle));
        textures.menu_tex = Some(tex);
        tex
    };

    let chat_tex = if let Some(tex) = textures.chat_tex {
        tex
    } else {
        let tex = contexts.add_image(bevy_egui::EguiTextureHandle::Strong(chat_handle));
        textures.chat_tex = Some(tex);
        tex
    };

    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };

    let scale_factor = ui_scale(ctx.content_rect().size());

    let inset = (HUD_INSET * scale_factor).round();
    let gap = (HUD_GAP * scale_factor).round();
    let icon_size = egui::Vec2::splat((28.0 * scale_factor).round());
    let resp = egui::Area::new(egui::Id::new("client_chatbox_area"))
        .anchor(egui::Align2::LEFT_TOP, egui::vec2(inset, inset))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(gap, 0.0);
                let menu_button = hud_icon_button(ui, menu_tex, icon_size, scale_factor);
                let chat_button = hud_icon_button(ui, chat_tex, icon_size, scale_factor);
                let menu_clicked = menu_button.clicked();
                let chat_clicked = chat_button.clicked();
                if menu_button.hovered() || chat_button.hovered() || menu_clicked || chat_clicked {
                    visibility.last_active = time.elapsed_secs_f64();
                }
                if menu_clicked {
                    menu.visible = !menu.visible;
                }
                if chat_clicked {
                    visibility.visible = !visibility.visible;
                }
            });
        });
    if resp.response.hovered() {
        visibility.last_active = time.elapsed_secs_f64();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_egui::{EguiContext, EguiUserTextures, PrimaryEguiContext};

    #[test]
    fn hud_menu_and_chat_buttons_toggle_their_own_panels() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Image>()
            .init_resource::<EguiUserTextures>()
            .init_resource::<MainMenuState>()
            .init_resource::<ChatPanelState>()
            .add_systems(Update, draw_chatbox);
        let mut context = EguiContext::default();
        let ctx = context.get_mut().clone();
        app.world_mut().spawn((context, PrimaryEguiContext));

        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 720.0),
            )),
            ..Default::default()
        };
        for _ in 0..2 {
            let _ = ctx.run_ui(input.clone(), |_| app.update());
        }

        for (x, menu_visible, chat_visible) in [
            (36.0, true, true),
            (96.0, true, false),
            (36.0, false, false),
        ] {
            let pos = egui::pos2(x, 36.0);
            let mut input = input.clone();
            input.events.push(egui::Event::PointerMoved(pos));
            for pressed in [true, false] {
                input.events.push(egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let _ = ctx.run_ui(input, |_| app.update());
            assert_eq!(
                app.world().resource::<MainMenuState>().visible,
                menu_visible
            );
            assert_eq!(
                app.world().resource::<ChatPanelState>().visible,
                chat_visible
            );
        }
    }
}
