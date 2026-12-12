use crate::common::net::player_life::PlayerLife;
use bevy_egui::egui;

fn rounded_vertical_gradient(
    rect: egui::Rect,
    corner_radius: f32,
    top: egui::Color32,
    bottom: egui::Color32,
) -> egui::Shape {
    let h = rect.height();
    let w = rect.width();
    if w <= 0.0 || h <= 0.0 {
        return egui::Shape::Noop;
    }
    let r = corner_radius.clamp(0.0, w * 0.5).clamp(0.0, h * 0.5);
    if r <= 0.5 {
        return egui::Shape::gradient_rect(rect, egui::Direction::TopDown, [top, bottom]);
    }
    let color_at = |y: f32| {
        let t = ((y - rect.min.y) / h).clamp(0.0, 1.0);
        top.lerp_to_gamma(bottom, t)
    };

    let segs = 8;
    let mut pts: Vec<egui::Pos2> = Vec::with_capacity(segs * 4 + 4);
    pts.push(egui::pos2(rect.min.x + r, rect.min.y));
    pts.push(egui::pos2(rect.max.x - r, rect.min.y));
    let tr_c = egui::pos2(rect.max.x - r, rect.min.y + r);
    for i in 1..=segs {
        let t = i as f32 / segs as f32;
        let a = -std::f32::consts::FRAC_PI_2 + t * std::f32::consts::FRAC_PI_2;
        pts.push(egui::pos2(tr_c.x + r * a.cos(), tr_c.y + r * a.sin()));
    }
    pts.push(egui::pos2(rect.max.x, rect.max.y - r));
    let br_c = egui::pos2(rect.max.x - r, rect.max.y - r);
    for i in 1..=segs {
        let t = i as f32 / segs as f32;
        let a = t * std::f32::consts::FRAC_PI_2;
        pts.push(egui::pos2(br_c.x + r * a.cos(), br_c.y + r * a.sin()));
    }
    pts.push(egui::pos2(rect.min.x + r, rect.max.y));
    let bl_c = egui::pos2(rect.min.x + r, rect.max.y - r);
    for i in 1..=segs {
        let t = i as f32 / segs as f32;
        let a = std::f32::consts::FRAC_PI_2 + t * std::f32::consts::FRAC_PI_2;
        pts.push(egui::pos2(bl_c.x + r * a.cos(), bl_c.y + r * a.sin()));
    }
    pts.push(egui::pos2(rect.min.x, rect.min.y + r));
    let tl_c = egui::pos2(rect.min.x + r, rect.min.y + r);
    for i in 1..segs {
        let t = i as f32 / segs as f32;
        let a = std::f32::consts::PI + t * std::f32::consts::FRAC_PI_2;
        pts.push(egui::pos2(tl_c.x + r * a.cos(), tl_c.y + r * a.sin()));
    }

    let center = rect.center();
    let mut mesh = egui::Mesh::default();
    mesh.vertices
        .push(egui::epaint::Vertex::untextured(center, color_at(center.y)));
    for p in &pts {
        mesh.vertices
            .push(egui::epaint::Vertex::untextured(*p, color_at(p.y)));
    }
    for i in 1..=pts.len() {
        let a = i as u32;
        let b = if i == pts.len() { 1 } else { i as u32 + 1 };
        mesh.indices.extend_from_slice(&[0, a, b]);
    }
    egui::Shape::from(mesh)
}

pub(super) fn paint_health_bar(ui: &egui::Ui, rect: egui::Rect, scale: f32, life: &PlayerLife) {
    let fraction = if life.is_alive() {
        life.health() / life.max_health()
    } else {
        0.0
    };
    let painter = ui.painter();
    let outer_radius = 6.0 * scale;
    let stroke_width = 2.0 * scale;
    let inner_rect = rect.shrink(stroke_width);
    let inner_radius = outer_radius - stroke_width;
    painter.rect_filled(
        rect,
        outer_radius,
        egui::Color32::from_rgba_unmultiplied(61, 61, 61, 153),
    );
    let fill = egui::Rect::from_min_size(
        inner_rect.min,
        egui::vec2(inner_rect.width() * fraction, inner_rect.height()),
    );
    painter.add(rounded_vertical_gradient(
        fill,
        inner_radius,
        egui::Color32::from_rgb(74, 184, 80),
        egui::Color32::from_rgb(48, 120, 52),
    ));
    painter.rect_stroke(
        rect,
        outer_radius,
        egui::Stroke::new(stroke_width, egui::Color32::from_gray(61)),
        egui::StrokeKind::Inside,
    );

    let medium = egui::FontFamily::Name("Medium".into());
    let has_medium = ui.fonts(|fonts| fonts.families().contains(&medium));
    let family = if has_medium {
        medium
    } else {
        egui::FontFamily::Proportional
    };
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        if life.is_alive() {
            "Health"
        } else {
            "Respawning…"
        },
        egui::FontId::new(14.0 * scale, family),
        egui::Color32::WHITE,
    );
}
