use avian3d::prelude::SpatialQuery;
use avian3d::prelude::SpatialQueryFilter;
use bevy::prelude::*;
use bevy_egui::EguiContexts;
use bevy_egui::egui;
use lightyear::prelude::*;

pub const NAMETAG_HEIGHT: f32 = 0.9;
pub const NAMETAG_CLOSE_HIDE: f32 = 1.0;
pub const NAMETAG_CLOSE_FULL: f32 = 2.5;
pub const NAMETAG_FAR_FADE_START: f32 = 15.0;
pub const NAMETAG_FAR_HIDE: f32 = 35.0;
pub const NAMETAG_BORDER_PX: f32 = 2.0;
pub const NAMETAG_REF_PX: f32 = 12.0;
pub const NAMETAG_REF_DIST: f32 = 12.0;
pub const NAMETAG_MIN_PX: f32 = 7.0;
pub const NAMETAG_MAX_PX: f32 = 16.0;
pub const NAMETAG_EDGE_MARGIN: f32 = 60.0;
pub const NAMETAG_OCCLUSION_SLACK: f32 = 0.8;

const BORDER_OFFSETS: [(f32, f32); 8] = [
    (-NAMETAG_BORDER_PX, -NAMETAG_BORDER_PX),
    (-NAMETAG_BORDER_PX, 0.0),
    (-NAMETAG_BORDER_PX, NAMETAG_BORDER_PX),
    (0.0, -NAMETAG_BORDER_PX),
    (0.0, NAMETAG_BORDER_PX),
    (NAMETAG_BORDER_PX, -NAMETAG_BORDER_PX),
    (NAMETAG_BORDER_PX, 0.0),
    (NAMETAG_BORDER_PX, NAMETAG_BORDER_PX),
];

pub fn nametag_close_alpha(distance: f32) -> f32 {
    ((distance - NAMETAG_CLOSE_HIDE) / (NAMETAG_CLOSE_FULL - NAMETAG_CLOSE_HIDE)).clamp(0.0, 1.0)
}

pub fn nametag_far_alpha(distance: f32) -> f32 {
    (1.0 - (distance - NAMETAG_FAR_FADE_START) / (NAMETAG_FAR_HIDE - NAMETAG_FAR_FADE_START))
        .clamp(0.0, 1.0)
}

pub fn nametag_alpha(distance: f32) -> f32 {
    nametag_close_alpha(distance) * nametag_far_alpha(distance)
}

pub fn nametag_hidden(
    is_local: bool,
    username_empty: bool,
    behind_camera: bool,
    distance: f32,
) -> bool {
    is_local
        || username_empty
        || behind_camera
        || distance < NAMETAG_CLOSE_HIDE
        || distance > NAMETAG_FAR_HIDE
}

pub fn nametag_font_size(distance: f32) -> f32 {
    (NAMETAG_REF_PX * NAMETAG_REF_DIST / distance.max(0.1))
        .clamp(NAMETAG_MIN_PX, NAMETAG_MAX_PX)
}

#[derive(Default)]
pub struct NametagDiag {
    started: bool,
    last_summary: f32,
    last_warn: f32,
    players: usize,
    remote: usize,
    drawn: usize,
    range_hidden: usize,
    occluded: usize,
    offscreen: usize,
    sample: String,
}

pub fn draw_nametags(
    mut contexts: EguiContexts,
    camera_query: Query<
        (&Camera, &GlobalTransform),
        With<crate::client::player::PlayerCamera>,
    >,
    fallback_query: Query<
        (&Camera, &GlobalTransform),
        (
            With<Camera>,
            Without<crate::client::player::PlayerCamera>,
        ),
    >,
    players: Query<
        (
            Entity,
            &crate::common::net::components::Player,
            &GlobalTransform,
            Option<&crate::client::components::LocalPlayer>,
            Option<&Predicted>,
            Option<&Interpolated>,
            Option<&crate::common::net::player_life::PlayerLife>,
        ),
        Without<Replicate>,
    >,
    spatial: SpatialQuery,
    mut diag: Local<NametagDiag>,
    time: Res<Time>,
) {
    let now = time.elapsed_secs();
    if !diag.started {
        diag.started = true;
        info!("NAMETAG: overlay active");
    }
    let Ok(ctx) = contexts.ctx_mut() else {
        if now - diag.last_warn > 5.0 {
            diag.last_warn = now;
            warn!("NAMETAG: egui context unavailable");
        }
        return;
    };
    let Some((camera, camera_global)) = camera_query
        .iter()
        .next()
        .or_else(|| fallback_query.iter().next())
    else {
        if now - diag.last_warn > 5.0 {
            diag.last_warn = now;
            warn!("NAMETAG: no camera found");
        }
        return;
    };
    let mut tracked = std::collections::HashSet::new();
    for (_, player, _, _, predicted, interpolated, _) in &players {
        if predicted.is_some() || interpolated.is_some() {
            tracked.insert(player.client_id);
        }
    }
    let bold_loaded = ctx.fonts(|fonts| {
        fonts
            .families()
            .contains(&egui::FontFamily::Name("Bold".into()))
    });
    let family = if bold_loaded {
        egui::FontFamily::Name("Bold".into())
    } else {
        egui::FontFamily::Proportional
    };
    let screen = ctx.content_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    let camera_translation = camera_global.translation();
    let camera_forward = camera_global.rotation() * Vec3::NEG_Z;
    let mut drawn_ids = std::collections::HashSet::new();
    diag.players = 0;
    diag.remote = 0;
    diag.drawn = 0;
    diag.range_hidden = 0;
    diag.occluded = 0;
    diag.offscreen = 0;
    diag.sample.clear();
    for (_, player, player_global, local_opt, predicted, interpolated, life) in &players {
        if life.is_some_and(|life| !life.is_alive()) {
            continue;
        }
        diag.players += 1;
        if local_opt.is_some() {
            continue;
        }
        let tracked_entity = predicted.is_some() || interpolated.is_some();
        if !tracked_entity
            && !tracked.is_empty()
            && tracked.contains(&player.client_id)
        {
            continue;
        }
        diag.remote += 1;
        if !drawn_ids.insert(player.client_id) {
            continue;
        }
        let name = player.username.trim();
        let empty = name.is_empty();
        let head = player_global.translation() + Vec3::Y * NAMETAG_HEIGHT;
        let to_head = head - camera_translation;
        let distance = to_head.length();
        if distance < 0.05 {
            continue;
        }
        let behind = to_head.dot(camera_forward) <= 0.0;
        if nametag_hidden(false, empty, behind, distance) {
            diag.range_hidden += 1;
            if diag.sample.is_empty() {
                diag.sample = format!(
                    "skip '{name}' hidden empty={empty} behind={behind} dist={distance:.1}"
                );
            }
            continue;
        }
        let direction = to_head / distance;
        if let Ok(ray_dir) = Dir3::new(direction) {
            let filter = SpatialQueryFilter::default().with_mask(0b0101);
            if let Some(hit) =
                spatial.cast_ray(camera_translation, ray_dir, distance, true, &filter)
            {
                if hit.distance < distance - NAMETAG_OCCLUSION_SLACK {
                    diag.occluded += 1;
                    if diag.sample.is_empty() {
                        diag.sample = format!(
                            "skip '{name}' occluded hit={:.1} dist={distance:.1}",
                            hit.distance
                        );
                    }
                    continue;
                }
            }
        }
        let Some(ndc) = camera.world_to_ndc(&camera_global, head) else {
            continue;
        };
        if ndc.z > 1.0 || ndc.z < -1.0 {
            continue;
        }
        let pos = egui::pos2(
            screen.min.x + (ndc.x * 0.5 + 0.5) * screen.width(),
            screen.min.y + (1.0 - (ndc.y * 0.5 + 0.5)) * screen.height(),
        );
        if pos.x < screen.min.x - NAMETAG_EDGE_MARGIN
            || pos.x > screen.max.x + NAMETAG_EDGE_MARGIN
            || pos.y < screen.min.y - NAMETAG_EDGE_MARGIN
            || pos.y > screen.max.y + NAMETAG_EDGE_MARGIN
        {
            diag.offscreen += 1;
            if diag.sample.is_empty() {
                diag.sample =
                    format!("skip '{name}' offscreen screen=({:.0},{:.0})", pos.x, pos.y);
            }
            continue;
        }
        let alpha = nametag_alpha(distance);
        if alpha <= 0.01 {
            continue;
        }
        let size = nametag_font_size(distance);
        let font = egui::FontId::new(size, family.clone());
        let opaque = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        let outline = egui::Color32::from_rgba_unmultiplied(10, 10, 10, opaque);
        let fill = egui::Color32::from_rgba_unmultiplied(255, 255, 255, opaque);
        for (ox, oy) in BORDER_OFFSETS {
            painter.text(
                pos + egui::vec2(ox, oy),
                egui::Align2::CENTER_CENTER,
                name,
                font.clone(),
                outline,
            );
        }
        painter.text(pos, egui::Align2::CENTER_CENTER, name, font, fill);
        diag.drawn += 1;
        if diag.sample.is_empty() {
            diag.sample = format!(
                "drew '{name}' dist={distance:.1} screen=({:.0},{:.0}) size={size:.0} alpha={alpha:.2}",
                pos.x, pos.y
            );
        }
    }
    if now - diag.last_summary >= 3.0 {
        diag.last_summary = now;
        info!(
            "NAMETAG: players={} remote={} drawn={} range_hidden={} occluded={} offscreen={} cam=({:.1},{:.1},{:.1}) {}",
            diag.players,
            diag.remote,
            diag.drawn,
            diag.range_hidden,
            diag.occluded,
            diag.offscreen,
            camera_translation.x,
            camera_translation.y,
            camera_translation.z,
            diag.sample
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_range_is_fully_hidden() {
        assert_eq!(nametag_close_alpha(0.0), 0.0);
        assert_eq!(nametag_close_alpha(NAMETAG_CLOSE_HIDE), 0.0);
        assert_eq!(nametag_close_alpha(NAMETAG_CLOSE_HIDE - 1.0), 0.0);
    }

    #[test]
    fn close_range_fades_in_smoothly() {
        let mid = (NAMETAG_CLOSE_HIDE + NAMETAG_CLOSE_FULL) * 0.5;
        let alpha = nametag_close_alpha(mid);
        assert!((alpha - 0.5).abs() < 0.01, "mid fade should be ~0.5, got {alpha}");
        assert!(nametag_close_alpha(NAMETAG_CLOSE_FULL) >= 1.0);
        assert!(nametag_close_alpha(NAMETAG_CLOSE_FULL + 5.0) >= 1.0);
    }

    #[test]
    fn far_range_stays_opaque_until_fade_start() {
        assert_eq!(nametag_far_alpha(5.0), 1.0);
        assert_eq!(nametag_far_alpha(NAMETAG_FAR_FADE_START), 1.0);
    }

    #[test]
    fn far_range_fades_out_smoothly() {
        let mid = (NAMETAG_FAR_FADE_START + NAMETAG_FAR_HIDE) * 0.5;
        let alpha = nametag_far_alpha(mid);
        assert!((alpha - 0.5).abs() < 0.01, "mid fade should be ~0.5, got {alpha}");
        assert_eq!(nametag_far_alpha(NAMETAG_FAR_HIDE), 0.0);
        assert_eq!(nametag_far_alpha(NAMETAG_FAR_HIDE + 10.0), 0.0);
    }

    #[test]
    fn combined_alpha_multiplies_both_ranges() {
        assert_eq!(nametag_alpha(0.5), 0.0);
        assert_eq!(nametag_alpha(NAMETAG_FAR_HIDE + 5.0), 0.0);
        let comfortable = (NAMETAG_CLOSE_FULL + NAMETAG_FAR_FADE_START) * 0.5;
        assert!((nametag_alpha(comfortable) - 1.0).abs() < 0.001);
    }

    #[test]
    fn hidden_flags_cover_roblox_cases() {
        assert!(nametag_hidden(true, false, false, 10.0));
        assert!(nametag_hidden(false, true, false, 10.0));
        assert!(nametag_hidden(false, false, true, 10.0));
        assert!(nametag_hidden(false, false, false, NAMETAG_CLOSE_HIDE - 0.1));
        assert!(nametag_hidden(false, false, false, NAMETAG_FAR_HIDE + 0.1));
        assert!(!nametag_hidden(false, false, false, 10.0));
    }

    #[test]
    fn font_size_matches_reference_at_reference_distance() {
        assert!((nametag_font_size(NAMETAG_REF_DIST) - NAMETAG_REF_PX).abs() < 0.001);
    }

    #[test]
    fn font_size_shrinks_with_distance() {
        let near = nametag_font_size(15.0);
        let far = nametag_font_size(25.0);
        assert!(far < near, "far {far} should be smaller than near {near}");
    }

    #[test]
    fn font_size_clamps_to_readable_bounds() {
        assert_eq!(nametag_font_size(0.5), NAMETAG_MAX_PX);
        assert_eq!(nametag_font_size(200.0), NAMETAG_MIN_PX);
    }
}
