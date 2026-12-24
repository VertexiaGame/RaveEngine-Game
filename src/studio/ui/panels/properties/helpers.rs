use crate::studio::ui::visuals as theme;
use bevy::pbr::ExtendedMaterial;
use bevy::prelude::*;
use bevy_egui::egui;

pub(crate) fn current_brick_color(
    entity: Entity,
    brick_colors: &Query<&mut crate::common::game::bricks::components::BrickColor>,
    materials: &Assets<
        ExtendedMaterial<
            StandardMaterial,
            crate::common::game::bricks::studs::ShadowOpacityExtension,
        >,
    >,
    studs_materials: &Assets<
        ExtendedMaterial<StandardMaterial, crate::common::game::bricks::studs::StudsExtension>,
    >,
    mat_opt: Option<
        &MeshMaterial3d<
            ExtendedMaterial<
                StandardMaterial,
                crate::common::game::bricks::studs::ShadowOpacityExtension,
            >,
        >,
    >,
    studs_mat_opt: Option<
        &MeshMaterial3d<
            ExtendedMaterial<StandardMaterial, crate::common::game::bricks::studs::StudsExtension>,
        >,
    >,
) -> Color {
    if let Ok(bc) = brick_colors.get(entity) {
        bc.color
    } else if let Some(studs_mat_handle) = studs_mat_opt {
        studs_materials
            .get(&studs_mat_handle.0)
            .map(|mat| mat.base.base_color)
            .unwrap_or(Color::srgb(0.84, 0.24, 0.16))
    } else if let Some(mat_handle) = mat_opt {
        materials
            .get(&mat_handle.0)
            .map(|mat| mat.base.base_color)
            .unwrap_or(Color::srgb(0.84, 0.24, 0.16))
    } else {
        Color::srgb(0.84, 0.24, 0.16)
    }
}

pub(crate) fn write_brick_color(
    commands: &mut Commands,
    brick_colors: &mut Query<&mut crate::common::game::bricks::components::BrickColor>,
    entity: Entity,
    color: Color,
) {
    if let Ok(mut bc) = brick_colors.get_mut(entity) {
        bc.color = color;
    } else {
        commands
            .entity(entity)
            .insert(crate::common::game::bricks::components::BrickColor { color });
    }
}

pub(crate) fn current_brick_material(
    entity: Entity,
    brick_materials: &Query<&crate::common::game::bricks::components::BrickMaterial>,
) -> crate::common::game::bricks::components::BrickMaterial {
    brick_materials
        .get(entity)
        .copied()
        .unwrap_or(crate::common::game::bricks::components::BrickMaterial::SmoothPlastic)
}

pub(crate) fn write_brick_material(
    commands: &mut Commands,
    entity: Entity,
    material: crate::common::game::bricks::components::BrickMaterial,
) {
    commands.entity(entity).insert(material);
}

pub(crate) fn draw_coord_edit(
    ui: &mut egui::Ui,
    label: &str,
    val: &mut f32,
    all_same: bool,
    unique_key: &str,
) -> Option<f32> {
    if !label.is_empty() {
        ui.label(label);
    }
    let id = ui.make_persistent_id(unique_key);
    let mut text = ui.data_mut(|d| {
        d.get_temp::<String>(id).unwrap_or_else(|| {
            if all_same {
                format!("{:.2}", val)
            } else {
                "—".to_string()
            }
        })
    });

    let res = ui.add(egui::TextEdit::singleline(&mut text).desired_width(45.0));
    if res.changed() {
        ui.data_mut(|d| d.insert_temp(id, text.clone()));
        if let Ok(parsed) = text.parse::<f32>() {
            return Some(parsed);
        }
    } else if !res.has_focus() {
        let expected = if all_same {
            format!("{:.2}", val)
        } else {
            "—".to_string()
        };
        if text != expected {
            ui.data_mut(|d| d.insert_temp(id, expected));
        }
    }
    None
}

pub(crate) fn asset_status_notice(
    asset_id: u32,
    asset_status: &crate::common::game::assets::status::AssetStatusCache,
    current_uid: Option<i32>,
    kind: &str,
) -> Option<(String, egui::Color32, f32)> {
    if asset_id == 0 {
        return None;
    }
    match asset_status.statuses.get(&asset_id) {
        Some(crate::common::game::assets::status::AssetStatus::Pending) => {
            let is_owner = match (asset_status.owner_uids.get(&asset_id), current_uid) {
                (Some(owner), Some(current)) => *owner == current,
                _ => false,
            };
            if is_owner {
                Some((
                    "This asset is pending, but because you are the creator, you are able to see it."
                        .to_string(),
                    theme::WARNING,
                    11.0,
                ))
            } else {
                Some((
                    "The asset is pending and has not been approved yet.".to_string(),
                    theme::WARNING,
                    12.0,
                ))
            }
        }
        Some(crate::common::game::assets::status::AssetStatus::Rejected) => Some((
            "The asset has been declined and cannot be used.".to_string(),
            theme::ERROR,
            12.0,
        )),
        Some(crate::common::game::assets::status::AssetStatus::NotFound) => {
            Some((format!("{kind} not found."), theme::ERROR, 12.0))
        }
        _ => None,
    }
}

pub(crate) fn draw_asset_status_row(
    ui: &mut egui::Ui,
    asset_id: u32,
    asset_status: &crate::common::game::assets::status::AssetStatusCache,
    current_uid: Option<i32>,
    kind: &str,
) {
    if let Some((text, color, size)) =
        asset_status_notice(asset_id, asset_status, current_uid, kind)
    {
        ui.label("");
        ui.label(egui::RichText::new(text).color(color).size(size));
        ui.end_row();
    }
}

pub(super) fn property_grid(id: &'static str) -> egui::Grid {
    egui::Grid::new(id)
        .num_columns(2)
        .min_col_width(76.0)
        .spacing([7.0, 3.0])
}

pub(super) fn property_choice<T: std::fmt::Debug + Copy + PartialEq>(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut T,
    items: &[T],
    all_same: bool,
) -> bool {
    ui.label(label);
    let mut selected = false;
    egui::ComboBox::from_id_salt(label)
        .selected_text(if all_same { format!("{value:?}") } else { "Mixed".into() })
        .show_ui(ui, |ui| {
            for &item in items {
                selected |= ui.selectable_value(value, item, format!("{item:?}")).clicked();
            }
        });
    ui.end_row();
    selected
}
