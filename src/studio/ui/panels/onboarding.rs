use crate::common::game::bricks::data::spawn_brick;
use crate::studio::ui::{components, visuals as theme};
use avian3d::prelude::CollisionLayers;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SelectedTemplate {
    #[default]
    Empty,
    Baseplate,
}

#[derive(Resource, Debug, Clone, PartialEq, Eq)]
pub struct OnboardingData {
    pub selected_template: SelectedTemplate,
    pub name: String,
    pub description: String,
    pub save_path: String,
    pub quick_open: bool,
}

impl Default for OnboardingData {
    fn default() -> Self {
        let save_path = std::env::current_dir()
            .map(|p| p.join("NewProject.vrtx").to_string_lossy().to_string())
            .unwrap_or_else(|_| "NewProject.vrtx".to_string());
        Self {
            selected_template: SelectedTemplate::Empty,
            name: "New Project".to_string(),
            description: "".to_string(),
            save_path,
            quick_open: false,
        }
    }
}

pub fn draw_onboarding(
    ctx: &egui::Context,
    next_onboarding_state: &mut ResMut<NextState<crate::studio::tools::OnboardingState>>,
    onboarding_state: &State<crate::studio::tools::OnboardingState>,
    onboarding_data: &mut OnboardingData,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    studs_materials: &mut Assets<
        ExtendedMaterial<StandardMaterial, crate::common::game::bricks::studs::StudsExtension>,
    >,
    studs_assets: &crate::common::game::bricks::studs::StudsAssets,
    count: &mut crate::common::game::bricks::data::BrickSpawnerCount,
    lighting_config: &mut ResMut<crate::client::sky::LightingConfig>,
    thumb_empty_tex: egui::TextureId,
    thumb_baseplate_tex: egui::TextureId,
    file_dialog_state: &crate::studio::ui::resources::FileDialogState,
    auth_flow: &mut crate::studio::auth::StudioAuthFlow,
    auth_store: &mut crate::studio::auth::StudioAuthStore,
) {
    let screen = ctx.content_rect();
    let width = (screen.width() - 48.0).clamp(150.0, 490.0);
    let height = (screen.height() - 80.0).max(85.0);

    egui::Window::new("Welcome to VERTEXIA")
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .resizable(false)
        .collapsible(false)
        .title_bar(false)
        .frame(components::raised_frame(&ctx.global_style()).inner_margin(egui::Margin::same(16)))
        .show(ctx, |ui| {
            ui.set_width(width);
            egui::ScrollArea::vertical().max_height(height).show(ui, |ui| match onboarding_state.get() {
                crate::studio::tools::OnboardingState::TemplateSelection => {
                    heading(ui, "Start a project", "Choose a template or open an existing VRTX project.");
                    let templates = [
                        (SelectedTemplate::Empty, "Empty", "Start with a blank world.", thumb_empty_tex),
                        (SelectedTemplate::Baseplate, "Baseplate", "Start with a build surface and a part.", thumb_baseplate_tex),
                    ];
                    let mut draw_template = |ui: &mut egui::Ui, i: usize| {
                        let (template, title, description, thumbnail) = templates[i];
                        if template_card(ui, title, description, thumbnail).clicked() {
                            onboarding_data.selected_template = template;
                            next_onboarding_state.set(crate::studio::tools::OnboardingState::BasicInfo);
                        }
                    };
                    if width >= 320.0 {
                        ui.columns(2, |columns| {
                            for (i, column) in columns.iter_mut().enumerate() {
                                draw_template(column, i);
                            }
                        });
                    } else {
                        for i in 0..templates.len() {
                            draw_template(ui, i);
                        }
                    }
                    ui.add_space(6.0);
                    ui.vertical_centered(|ui| {
                        let is_open = file_dialog_state.is_open.load(std::sync::atomic::Ordering::Relaxed);
                        let quick_open_btn = ui.add_enabled(
                            !is_open,
                            egui::Button::new("Open existing project…").frame_when_inactive(false),
                        );
                        if quick_open_btn.hovered() {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                        }
                        if quick_open_btn.clicked() {
                            onboarding_data.quick_open = true;
                            file_dialog_state.is_open.store(true, std::sync::atomic::Ordering::Relaxed);
                            let tx = file_dialog_state.tx.clone();
                            std::thread::spawn(move || {
                                if let Some(path) = crate::studio::ui::resources::pick_file_dialog("VRTX Project") {
                                    let _ = tx.send(crate::studio::ui::resources::FileDialogResult::OpenFile(path));
                                } else {
                                    let _ = tx.send(crate::studio::ui::resources::FileDialogResult::Cancel);
                                }
                            });
                        }
                    });
                }
                crate::studio::tools::OnboardingState::BasicInfo => {
                    heading(ui, "Project details", "Name your project and choose where to save it.");
                    ui.horizontal(|ui| {
                        let window_width = ui.available_width();
                        let column_width = (window_width - 6.0).min(360.0);
                        let side_space = ((window_width - column_width) / 2.0).max(0.0);
                        ui.add_space(side_space);

                        ui.vertical(|ui| {
                            let label_size = 11.0;

                            ui.label(egui::RichText::new("Name").size(label_size).strong());
                            ui.add(egui::TextEdit::singleline(&mut onboarding_data.name).desired_width(column_width));
                            ui.add_space(6.0);

                            ui.label(egui::RichText::new("Description").size(label_size).strong());
                            ui.add(egui::TextEdit::multiline(&mut onboarding_data.description).desired_width(column_width).desired_rows(3));
                            ui.add_space(6.0);

                            ui.label(egui::RichText::new("Save path").size(label_size).strong());
                            ui.horizontal(|ui| {
                                ui.add(egui::TextEdit::singleline(&mut onboarding_data.save_path).desired_width((column_width - 93.0).max(50.0)));
                                let is_open = file_dialog_state.is_open.load(std::sync::atomic::Ordering::Relaxed);
                                if ui.add_enabled(!is_open, egui::Button::new("Browse...")).clicked() {
                                    file_dialog_state.is_open.store(true, std::sync::atomic::Ordering::Relaxed);
                                    let tx = file_dialog_state.tx.clone();
                                    std::thread::spawn(move || {
                                        if let Some(path) = crate::studio::ui::resources::save_file_dialog("VRTX Project") {
                                            let _ = tx.send(crate::studio::ui::resources::FileDialogResult::BrowseSavePath(path));
                                        } else {
                                            let _ = tx.send(crate::studio::ui::resources::FileDialogResult::Cancel);
                                        }
                                    });
                                }
                            });
                        });
                    });

                    ui.add_space(10.0);
                    ui.vertical_centered(|ui| {
                        let create_btn = components::action(ui, "Create project", true, theme::ACCENT);

                        if create_btn.clicked() {
                            next_onboarding_state.set(crate::studio::tools::OnboardingState::Login);

                            let mut bricks = Vec::new();
                            if onboarding_data.selected_template == SelectedTemplate::Baseplate {
                                bricks.push(crate::common::core::vrtx::VrtxBrick {
                                    detectors: Vec::new(),
                                    spawn_location: None,
                                    name: "Baseplate".to_string(),
                                    transform: Transform::from_xyz(0.0, -0.14, 0.0).with_scale(Vec3::new(25.0, 1.0, 50.0)),
                                    shape: crate::common::game::bricks::components::BrickShape::Block,
                                    color: Color::Srgba(Srgba::new(0.22, 0.52, 0.28, 1.0)),
                                    physics_enabled: false,
                                    bounciness: 0.3,
                                    player_can_collide: true,
                                    friction: 0.3,
                                    gravity_scale: 1.0,
                                    mass: 1.0,
                                    show_studs: true,
                                    disable_bevel: false,
                                    material: crate::common::game::bricks::components::BrickMaterial::SmoothPlastic,
                                });
                                bricks.push(crate::common::core::vrtx::VrtxBrick {
                                    detectors: Vec::new(),
                                    spawn_location: None,
                                    name: "Part0".to_string(),
                                    transform: Transform::from_xyz(0.0, 0.14, 0.0),
                                    shape: crate::common::game::bricks::components::BrickShape::Block,
                                    color: Color::Srgba(Srgba::new(0.84, 0.24, 0.16, 1.0)),
                                    physics_enabled: true,
                                    bounciness: 0.3,
                                    player_can_collide: true,
                                    friction: 0.3,
                                    gravity_scale: 1.0,
                                    mass: 1.0,
                                    show_studs: true,
                                    disable_bevel: false,
                                    material: crate::common::game::bricks::components::BrickMaterial::SmoothPlastic,
                                });
                            }

                            let state = crate::common::core::vrtx::VrtxFileState {
                                version: crate::common::core::vrtx::FORMAT_VERSION,
                                gravity: Vec3::new(0.0, -186.9 * 0.28, 0.0),
                                settings: crate::common::core::vrtx::VrtxSettings {
                                    ssao: false,
                                    bloom: true,
                                    show_studs: true,
                                    disable_all_bevels: false,
                                },
                                lighting: crate::common::core::vrtx::VrtxLighting::from(&**lighting_config),
                                players: crate::common::core::vrtx::VrtxPlayers::default(),
                                tools: Vec::new(),
                                camera_transform: Transform::from_xyz(-10.0, 10.0, -10.0).looking_at(Vec3::ZERO, Vec3::Y),
                                bricks,
                                scripts: Vec::new(),
                                images: Vec::new(),
                                meshes: Vec::new(),
                                textures: Vec::new(),
                                sounds: Vec::new(),
                            };

                            let _ = state.save_to_file(&onboarding_data.save_path);

                            if onboarding_data.selected_template == SelectedTemplate::Baseplate {
                                commands.spawn((
                                    Transform::from_xyz(0.0, -0.14, 0.0).with_scale(Vec3::new(25.0, 1.0, 50.0)),
                                    crate::common::game::bricks::components::Brick,
                                    crate::common::game::bricks::components::BrickShapeComponent { shape: crate::common::game::bricks::components::BrickShape::Block, disable_bevel: false },
                                    crate::common::game::bricks::components::BrickPhysics {
                                        enabled: false,
                                        bounciness: 0.3,
                                        player_can_collide: true,
                                        friction: 0.3,
                                        gravity_scale: 1.0,
                                        mass: 1.0,
                                    },
                                    crate::common::game::bricks::components::BrickColor { color: Color::srgb(0.22, 0.52, 0.28) },
                                    crate::common::game::bricks::components::BrickMaterial::default(),
                                    CollisionLayers::from_bits(0b0001, 0xFFFF_FFFF),
                                    Pickable::default(),
                                    Name::new("Baseplate"),
                                ));

                                spawn_brick(commands, meshes, studs_materials, studs_assets, count, Vec3::new(0.0, 0.14, 0.0), crate::common::game::bricks::components::BrickShape::Block);
                            }
                        }
                    });
                }
                crate::studio::tools::OnboardingState::Login => {
                    heading(ui, "Sign in to VERTEXIA", "Connect your account to publish your projects.");
                    if let Some(creds) = auth_store.credentials.clone() {
                        ui.vertical_centered(|ui| {
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new(format!("Logged in as {} (ID {})", creds.username, creds.uid)).size(13.0).color(theme::SUCCESS).strong());
                            ui.add_space(12.0);
                            let cont_btn = components::action(ui, "Continue to Studio", true, theme::ACCENT);
                            if cont_btn.clicked() {
                                next_onboarding_state.set(crate::studio::tools::OnboardingState::Inactive);
                            }
                            ui.add_space(10.0);
                            let logout_btn = ui.add(egui::Label::new(egui::RichText::new("Logout and switch account").size(11.0).underline()).sense(egui::Sense::click()));
                            if logout_btn.hovered() { ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand); }
                            if logout_btn.clicked() {
                                crate::studio::auth::clear_studio_credentials();
                                auth_store.credentials = None;
                                auth_flow.error = None;
                            }
                            ui.add_space(12.0);
                            let reauth_btn = ui.add(egui::Button::new(egui::RichText::new("Re-authenticate").size(11.0)));
                            if reauth_btn.clicked() {
                                let _ = crate::studio::auth::start_studio_auth_flow(auth_flow);
                            }
                        });
                    } else if auth_flow.is_polling {
                        ui.vertical_centered(|ui| {
                            ui.add(egui::Spinner::new().size(28.0).color(theme::ACCENT));
                            ui.add_space(10.0);
                            ui.label(egui::RichText::new("Waiting for browser authentication...").size(13.0).strong());
                            ui.label(egui::RichText::new("Complete login in your browser, then return here.").size(11.0).color(theme::MUTED));
                            if let Some(err) = auth_flow.error.clone() {
                                ui.add_space(8.0);
                                ui.label(egui::RichText::new(err).size(11.0).color(theme::ERROR));
                            }
                            ui.add_space(12.0);
                            if ui.add(egui::Button::new("Cancel")).clicked() {
                                *auth_flow = Default::default();
                            }
                            ui.add_space(8.0);
                            if ui.add(egui::Button::new(egui::RichText::new("Open browser again").size(11.0))).clicked() {
                                if let Some(url) = &auth_flow.auth_url {
                                    crate::studio::auth::open_browser(url);
                                }
                            }
                        });
                    } else {
                        ui.vertical_centered(|ui| {
                            let login_btn = components::action(ui, "Sign in with browser", true, theme::ACCENT);

                            if login_btn.clicked() {
                                if let Err(e) = crate::studio::auth::start_studio_auth_flow(auth_flow) {
                                    auth_flow.error = Some(e);
                                }
                            }

                            if let Some(err) = auth_flow.error.clone() {
                                ui.add_space(8.0);
                                ui.label(egui::RichText::new(err).size(11.0).color(theme::ERROR).strong());
                            }

                            ui.add_space(6.0);

                            let skip_btn = ui.add(
                                egui::Label::new(
                                    egui::RichText::new("No thanks, use without login")
                                        .size(12.0)
                                        .underline()
                                )
                                .sense(egui::Sense::click())
                            );

                            if skip_btn.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }

                            if skip_btn.clicked() {
                                next_onboarding_state.set(crate::studio::tools::OnboardingState::Inactive);
                            }
                        });
                    }
                }
                _ => {}
            });
        });
}

fn heading(ui: &mut egui::Ui, title: &str, description: &str) {
    ui.label(
        egui::RichText::new(title)
            .size(22.0)
            .strong()
            .color(theme::INK),
    );
    ui.label(egui::RichText::new(description).color(theme::MUTED));
    ui.add_space(8.0);
}

fn template_card(
    ui: &mut egui::Ui,
    title: &str,
    description: &str,
    thumbnail: egui::TextureId,
) -> egui::Response {
    let width = ui.available_width();
    let image_width = (width - 18.0).max(30.0);
    let image_height = (image_width * 0.58).min(120.0);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, image_height + 64.0), egui::Sense::click());
    let (fill, stroke) = if response.hovered() || response.has_focus() {
        (theme::ACCENT_LIGHT, theme::ACCENT_BORDER)
    } else {
        (theme::CHROME, theme::BORDER)
    };
    ui.painter().rect(
        rect,
        7,
        fill,
        egui::Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(9.0)), |ui| {
        ui.add(
            egui::Image::new((thumbnail, egui::vec2(image_width, image_height))).corner_radius(5),
        );
        ui.label(
            egui::RichText::new(title)
                .size(15.0)
                .family(theme::medium(ui)),
        );
        ui.label(egui::RichText::new(description).small().color(theme::MUTED));
    });
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), title)
    });
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
