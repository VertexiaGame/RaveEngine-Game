use bevy_egui::egui::{self, Color32, Id, Pos2, Rect, Stroke, StrokeKind, vec2};

use super::{
    components,
    visuals::{ACCENT, BORDER_STRONG, INK, SURFACE},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelKind {
    Explorer,
    Properties,
    Output,
    Viewport,
}

impl PanelKind {
    const ALL: [Self; 4] = [
        Self::Explorer,
        Self::Properties,
        Self::Output,
        Self::Viewport,
    ];

    fn index(self) -> usize {
        match self {
            Self::Explorer => 0,
            Self::Properties => 1,
            Self::Output => 2,
            Self::Viewport => 3,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Explorer => "Explorer",
            Self::Properties => "Properties",
            Self::Output => "Output",
            Self::Viewport => "Viewport",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Explorer => "studio_explorer",
            Self::Properties => "studio_properties",
            Self::Output => "studio_output",
            Self::Viewport => "studio_viewport",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DockSide {
    Left,
    Right,
    Top,
    Bottom,
}

impl DockSide {
    const ALL: [Self; 4] = [Self::Top, Self::Bottom, Self::Left, Self::Right];

    fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
            Self::Top => 2,
            Self::Bottom => 3,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Left => "studio_dock_left",
            Self::Right => "studio_dock_right",
            Self::Top => "studio_dock_top",
            Self::Bottom => "studio_dock_bottom",
        }
    }

    fn default_size(self) -> f32 {
        match self {
            Self::Left => 218.0,
            Self::Right => 274.0,
            Self::Top => 200.0,
            Self::Bottom => 176.0,
        }
    }

    fn remaining_rect(self, mut workspace: Rect, dock: Rect) -> Rect {
        match self {
            Self::Left => workspace.min.x = dock.right(),
            Self::Right => workspace.max.x = dock.left(),
            Self::Top => workspace.min.y = dock.bottom(),
            Self::Bottom => workspace.max.y = dock.top(),
        }
        workspace
    }

    fn dock_rect(self, mut workspace: Rect, size: f32) -> Rect {
        match self {
            Self::Left => workspace.max.x = (workspace.left() + size).min(workspace.right()),
            Self::Right => workspace.min.x = (workspace.right() - size).max(workspace.left()),
            Self::Top => workspace.max.y = (workspace.top() + size).min(workspace.bottom()),
            Self::Bottom => workspace.min.y = (workspace.bottom() - size).max(workspace.top()),
        }
        workspace
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placement {
    Docked(DockSide),
    Floating,
    Center,
}

impl Placement {
    const ALL: [Self; 5] = [
        Self::Docked(DockSide::Left),
        Self::Docked(DockSide::Right),
        Self::Docked(DockSide::Top),
        Self::Docked(DockSide::Bottom),
        Self::Floating,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Docked(DockSide::Left) => "Dock left",
            Self::Docked(DockSide::Right) => "Dock right",
            Self::Docked(DockSide::Top) => "Dock top",
            Self::Docked(DockSide::Bottom) => "Dock bottom",
            Self::Floating => "Float panel",
            Self::Center => "Dock viewport in center",
        }
    }
}

#[derive(Clone, Copy)]
struct PanelState {
    placement: Placement,
    visible: bool,
    float_pos: Pos2,
}

#[derive(Clone, Copy)]
struct DraggedPanel {
    kind: PanelKind,
    grab_offset: egui::Vec2,
}

#[derive(Clone)]
pub struct StudioLayout {
    panels: [PanelState; 4],
    active: [Option<PanelKind>; 4],
    dragging: Option<DraggedPanel>,
}

pub struct LayoutResult {
    pub rects: Vec<Rect>,
    shown: [bool; 4],
    pub dragging: bool,
}

impl LayoutResult {
    pub fn is_shown(&self, kind: PanelKind) -> bool {
        self.shown[kind.index()]
    }
}

impl Default for StudioLayout {
    fn default() -> Self {
        Self {
            panels: [
                PanelState {
                    placement: Placement::Docked(DockSide::Left),
                    visible: true,
                    float_pos: Pos2::ZERO,
                },
                PanelState {
                    placement: Placement::Docked(DockSide::Right),
                    visible: true,
                    float_pos: Pos2::ZERO,
                },
                PanelState {
                    placement: Placement::Docked(DockSide::Bottom),
                    visible: true,
                    float_pos: Pos2::ZERO,
                },
                PanelState {
                    placement: Placement::Center,
                    visible: true,
                    float_pos: Pos2::ZERO,
                },
            ],
            active: [
                Some(PanelKind::Explorer),
                Some(PanelKind::Properties),
                None,
                Some(PanelKind::Output),
            ],
            dragging: None,
        }
    }
}

impl StudioLayout {
    pub fn load(ctx: &egui::Context) -> Self {
        ctx.data_mut(|data| {
            data.get_temp(Id::new("studio_dock_layout"))
                .unwrap_or_default()
        })
    }

    pub fn save(&self, ctx: &egui::Context) {
        ctx.data_mut(|data| data.insert_temp(Id::new("studio_dock_layout"), self.clone()));
    }

    pub(super) fn reveal_viewport(&mut self) {
        let kind = PanelKind::Viewport;
        let panel = &mut self.panels[kind.index()];
        panel.visible = true;
        if let Placement::Docked(side) = panel.placement {
            self.active[side.index()] = Some(kind);
        }
    }

    pub fn view_menu(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("Panels").strong());
        for kind in PanelKind::ALL {
            let state = &mut self.panels[kind.index()];
            if ui.checkbox(&mut state.visible, kind.title()).changed() && state.visible {
                if let Placement::Docked(side) = state.placement {
                    self.active[side.index()] = Some(kind);
                }
            }
        }
        ui.add_space(4.0);
        if ui.button("Reset panel layout").clicked() {
            *self = Self::default();
            ui.ctx().data_mut(|data| {
                for side in DockSide::ALL {
                    data.remove::<egui::containers::panel::PanelState>(Id::new(side.id()));
                }
            });
            ui.close();
        }
    }

    fn tabs_on(&self, side: DockSide, available: impl Fn(PanelKind) -> bool) -> Vec<PanelKind> {
        PanelKind::ALL
            .into_iter()
            .filter(|kind| {
                let panel = self.panels[kind.index()];
                panel.visible && panel.placement == Placement::Docked(side) && available(*kind)
            })
            .collect()
    }

    fn tab_bar(
        &mut self,
        ui: &mut egui::Ui,
        tabs: &[PanelKind],
        active: &mut PanelKind,
        window_pos: Option<Pos2>,
    ) {
        let header_size = components::panel_header_size(ui);
        let header_rect = Rect::from_min_size(ui.available_rect_before_wrap().min, header_size);
        let header = ui.interact(
            header_rect,
            ui.id().with("panel_header"),
            egui::Sense::click_and_drag(),
        );
        let primary = egui::PointerButton::Primary;
        let mut dragged = header.drag_started_by(primary).then_some(*active);
        if self.dragging.is_none() {
            header
                .on_hover_cursor(egui::CursorIcon::Grab)
                .on_hover_text("Drag to move this panel");
        }
        let header = components::panel_header(
            ui,
            egui::Button::new("×").sense(egui::Sense::click_and_drag()),
            true,
            "Close panel (restore it from View)",
            |ui| {
                let gaps = ui.spacing().item_spacing.x * tabs.len().saturating_sub(1) as f32;
                let width = ((ui.available_width() - gaps) / tabs.len() as f32).max(0.0);
                for &kind in tabs {
                    let response = ui
                        .push_id(kind.id(), |ui| {
                            let title = components::panel_title(kind.title());
                            if tabs.len() == 1 {
                                ui.add(
                                    egui::Label::new(title)
                                        .truncate()
                                        .sense(egui::Sense::click_and_drag()),
                                )
                            } else {
                                ui.add_sized(
                                    [width, header_size.y],
                                    egui::Button::selectable(*active == kind, title)
                                        .stroke(Stroke::NONE)
                                        .truncate()
                                        .sense(egui::Sense::click_and_drag()),
                                )
                            }
                        })
                        .inner;
                    #[cfg(test)]
                    ui.ctx().data_mut(|data| {
                        data.insert_temp(Id::new(("test_panel_tab", kind.id())), response.rect)
                    });
                    let tab_dragged = response.drag_started_by(primary);
                    if response.clicked() || tab_dragged {
                        *active = kind;
                    }
                    if tab_dragged {
                        dragged = Some(kind);
                    }
                    if self.dragging.is_none() && dragged.is_none() {
                        response
                            .on_hover_cursor(egui::CursorIcon::Grab)
                            .on_hover_text(format!("{} · Drag to move", kind.title()));
                    }
                }
            },
        );
        let close = header.inner;
        #[cfg(test)]
        ui.ctx().data_mut(|data| {
            data.insert_temp(Id::new(("test_panel_close", active.id())), close.rect);
            data.insert_temp(Id::new(("test_panel_header", active.id())), header_rect);
        });
        if close.drag_started_by(primary) {
            dragged = Some(*active);
        } else if close.clicked() {
            self.panels[active.index()].visible = false;
        }
        if let Some(kind) = dragged {
            let press_pos = ui.input(|input| input.pointer.press_origin());
            let grab_offset = press_pos
                .zip(window_pos)
                .map_or(vec2(40.0, 14.0), |(press, origin)| press - origin);
            self.dragging = Some(DraggedPanel { kind, grab_offset });
        }
    }

    fn dock_panel(
        &mut self,
        ctx: &egui::Context,
        side: DockSide,
        available: &impl Fn(PanelKind) -> bool,
        workspace: Rect,
        draw: &mut impl FnMut(PanelKind, &mut egui::Ui) -> Option<Rect>,
        shown: &mut [bool; 4],
    ) -> Option<Rect> {
        let tabs = self.tabs_on(side, available);
        if tabs.is_empty() {
            return None;
        }
        let mut active = self.active[side.index()]
            .filter(|kind| tabs.contains(kind))
            .unwrap_or(tabs[0]);
        let (panel, min, max): (_, f32, f32) = match side {
            DockSide::Left => (
                egui::Panel::left(side.id()),
                146.0,
                workspace.width() * 0.39,
            ),
            DockSide::Right => (
                egui::Panel::right(side.id()),
                160.0,
                workspace.width() * 0.41,
            ),
            DockSide::Top => (egui::Panel::top(side.id()), 96.0, workspace.height() * 0.38),
            DockSide::Bottom => (
                egui::Panel::bottom(side.id()),
                106.0,
                workspace.height() * 0.41,
            ),
        };
        let maximum = max.max(36.0);
        let frame = components::panel_frame(&ctx.global_style());
        let frame = if tabs.contains(&PanelKind::Viewport) {
            frame.fill(Color32::TRANSPARENT)
        } else {
            frame
        };
        #[allow(deprecated)]
        let response = panel
            .size_range(min.min(maximum)..=maximum)
            .default_size(side.default_size().min(maximum))
            .resizable(true)
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_min_size(ui.available_size());
                active = self.panel_contents(ui, &tabs, active, None, frame, draw).0;
            });
        self.active[side.index()] = Some(active);
        shown[active.index()] = true;
        Some(response.response.rect)
    }

    fn panel_contents(
        &mut self,
        ui: &mut egui::Ui,
        tabs: &[PanelKind],
        mut active: PanelKind,
        window_pos: Option<Pos2>,
        frame: egui::Frame,
        draw: &mut impl FnMut(PanelKind, &mut egui::Ui) -> Option<Rect>,
    ) -> (PanelKind, Option<Rect>) {
        let painter = ui.ctx().layer_painter(ui.layer_id());
        let backdrop = (!frame.fill.is_opaque()).then(|| painter.add(egui::Shape::Noop));
        self.tab_bar(ui, tabs, &mut active, window_pos);
        let cutout = ui.push_id(active.id(), |ui| draw(active, ui)).inner;
        if let Some(slot) = backdrop {
            let outer = frame
                .fill_rect(ui.max_rect())
                .intersect(ui.ctx().content_rect());
            paint_surface(&painter, slot, outer, cutout);
        }
        (active, cutout)
    }

    fn floating_panel(
        &mut self,
        ctx: &egui::Context,
        kind: PanelKind,
        workspace: Rect,
        draw: &mut impl FnMut(PanelKind, &mut egui::Ui) -> Option<Rect>,
    ) -> egui::InnerResponse<Option<Rect>> {
        let panel = self.panels[kind.index()];
        let pos = clamp_floating_position(panel.float_pos, workspace);
        let is_viewport = kind == PanelKind::Viewport;
        egui::Area::new(Id::new((kind.id(), "floating_area")))
            // The camera is behind the UI. Other floating panels must cover its cutout.
            .order(if is_viewport {
                egui::Order::Background
            } else {
                egui::Order::Middle
            })
            .movable(false)
            .sense(egui::Sense::hover())
            .fixed_pos(pos)
            .constrain_to(workspace)
            .fade_in(!is_viewport)
            .show(ctx, |ui| {
                let window_pos = ui.min_rect().min;
                // A filled window shadow would be visible through a transparent scene surface.
                let frame = components::raised_frame(ui.style())
                    .inner_margin(ui.spacing().menu_margin)
                    .shadow(egui::epaint::Shadow::NONE);
                let frame = if is_viewport {
                    frame.fill(Color32::TRANSPARENT)
                } else {
                    frame
                };
                let max_size =
                    (workspace.size() - frame.total_margin().sum()).max(egui::Vec2::ZERO);
                frame
                    .show(ui, |ui| {
                        egui::Resize::default()
                            .id(Id::new((kind.id(), "floating_size")))
                            .default_size(egui::vec2(320.0, 300.0))
                            .min_size(egui::vec2(180.0, 120.0).min(max_size))
                            .max_size(max_size)
                            .with_stroke(false)
                            .show(ui, |ui| {
                                self.panel_contents(
                                    ui,
                                    &[kind],
                                    kind,
                                    Some(window_pos),
                                    frame,
                                    draw,
                                )
                                .1
                            })
                    })
                    .inner
            })
    }

    #[allow(deprecated)]
    pub(super) fn show_center(
        &mut self,
        ctx: &egui::Context,
        mut draw: impl FnMut(PanelKind, &mut egui::Ui) -> Option<Rect>,
    ) {
        let kind = PanelKind::Viewport;
        let panel = self.panels[kind.index()];
        let workspace = ctx.available_rect();
        if !workspace.is_positive() {
            return;
        }

        let painter = ctx.layer_painter(egui::LayerId::background());
        let slot = painter.add(egui::Shape::Noop);
        match (panel.visible, panel.placement) {
            (true, Placement::Center) => {
                let frame = components::panel_frame(&ctx.global_style()).fill(Color32::TRANSPARENT);
                egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
                    self.panel_contents(ui, &[kind], kind, None, frame, &mut draw);
                });
            }
            (true, Placement::Floating) => {
                let response = self.floating_panel(ctx, kind, workspace, &mut draw);
                paint_surface(&painter, slot, workspace, response.inner);
            }
            _ => paint_surface(&painter, slot, workspace, None),
        }
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        workspace: Rect,
        available: impl Fn(PanelKind) -> bool,
        mut draw: impl FnMut(PanelKind, &mut egui::Ui) -> Option<Rect>,
    ) -> LayoutResult {
        let mut rects = Vec::new();
        let mut viewport = workspace;
        let mut dock_rects = [None; 4];
        let mut shown = [false; 4];
        for side in DockSide::ALL {
            if let Some(rect) =
                self.dock_panel(ctx, side, &available, workspace, &mut draw, &mut shown)
            {
                viewport = side.remaining_rect(viewport, rect);
                dock_rects[side.index()] = Some(rect);
                rects.push(rect);
            }
        }
        for kind in PanelKind::ALL {
            let panel = self.panels[kind.index()];
            if kind != PanelKind::Viewport
                && panel.visible
                && panel.placement == Placement::Floating
                && available(kind)
            {
                let response = self.floating_panel(ctx, kind, workspace, &mut draw);
                rects.push(response.response.rect);
                shown[kind.index()] = true;
            }
        }

        let was_dragging = self.dragging.is_some();
        if let Some(dragged) = self.dragging {
            let (pointer, released, down, cancel) = ctx.input(|input| {
                (
                    input.pointer.latest_pos(),
                    input.pointer.primary_released(),
                    input.pointer.primary_down(),
                    input.key_pressed(egui::Key::Escape),
                )
            });
            let mut guide = dock_guide(workspace, viewport).to_vec();
            if dragged.kind == PanelKind::Viewport {
                let float = guide[4].1;
                let offset = float.width() + 3.0;
                guide.push((Placement::Center, float.translate(vec2(offset, offset))));
            }
            let target = pointer.and_then(|pos| target_at(pos, workspace, &dock_rects, &guide));
            if !cancel && released {
                if let Some((pos, placement)) = pointer.zip(target) {
                    self.move_panel(
                        dragged.kind,
                        placement,
                        pos - dragged.grab_offset,
                        workspace,
                    );
                    ctx.request_repaint();
                }
            } else if !cancel && down {
                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                paint_drag_overlay(
                    ctx,
                    workspace,
                    &dock_rects,
                    &guide,
                    dragged.kind,
                    pointer.zip(target),
                    viewport,
                );
            }
            if cancel || released || !down {
                self.dragging = None;
            }
        }
        LayoutResult {
            rects,
            shown,
            dragging: was_dragging,
        }
    }

    fn move_panel(
        &mut self,
        kind: PanelKind,
        placement: Placement,
        float_pos: Pos2,
        workspace: Rect,
    ) {
        let panel = &mut self.panels[kind.index()];
        panel.placement = placement;
        if let Placement::Docked(side) = placement {
            self.active[side.index()] = Some(kind);
        } else if placement == Placement::Floating {
            panel.float_pos = clamp_floating_position(float_pos, workspace);
        }
    }
}

fn paint_surface(
    painter: &egui::Painter,
    slot: egui::layers::ShapeIdx,
    outer: Rect,
    cutout: Option<Rect>,
) {
    let fill = |rect| egui::Shape::rect_filled(rect, 0.0, SURFACE);
    let Some(hole) = cutout
        .map(|rect| rect.intersect(outer))
        .filter(Rect::is_positive)
    else {
        painter.set(slot, fill(outer));
        return;
    };
    let shapes = [
        Rect::from_min_max(outer.min, egui::pos2(outer.right(), hole.top())),
        Rect::from_min_max(egui::pos2(outer.left(), hole.bottom()), outer.max),
        Rect::from_min_max(
            egui::pos2(outer.left(), hole.top()),
            egui::pos2(hole.left(), hole.bottom()),
        ),
        Rect::from_min_max(
            egui::pos2(hole.right(), hole.top()),
            egui::pos2(outer.right(), hole.bottom()),
        ),
    ]
    .into_iter()
    .filter(Rect::is_positive)
    .map(fill)
    .collect();
    painter.set(slot, egui::Shape::Vec(shapes));
}

fn clamp_floating_position(pos: Pos2, workspace: Rect) -> Pos2 {
    let max = egui::pos2(
        (workspace.right() - 120.0).max(workspace.left()),
        (workspace.bottom() - 40.0).max(workspace.top()),
    );
    egui::pos2(
        pos.x.clamp(workspace.left(), max.x),
        pos.y.clamp(workspace.top(), max.y),
    )
}

fn dock_guide(workspace: Rect, viewport: Rect) -> [(Placement, Rect); 5] {
    let area = if viewport.width().min(viewport.height()) >= 144.0 {
        viewport
    } else {
        workspace
    };
    let cell = (area.width().min(area.height()) / 3.5).clamp(0.0, 40.0);
    let pitch = cell + 3.0;
    Placement::ALL.map(|placement| {
        let offset = match placement {
            Placement::Docked(DockSide::Left) => vec2(-pitch, 0.0),
            Placement::Docked(DockSide::Right) => vec2(pitch, 0.0),
            Placement::Docked(DockSide::Top) => vec2(0.0, -pitch),
            Placement::Docked(DockSide::Bottom) => vec2(0.0, pitch),
            Placement::Center | Placement::Floating => egui::Vec2::ZERO,
        };
        (
            placement,
            Rect::from_center_size(area.center() + offset, egui::Vec2::splat(cell)),
        )
    })
}

fn target_at(
    pos: Pos2,
    workspace: Rect,
    docks: &[Option<Rect>; 4],
    guide: &[(Placement, Rect)],
) -> Option<Placement> {
    if !workspace.contains(pos) {
        return None;
    }
    if let Some((placement, _)) = guide.iter().find(|(_, rect)| rect.contains(pos)) {
        return Some(*placement);
    }
    for side in DockSide::ALL {
        if docks[side.index()].is_some_and(|rect| rect.contains(pos)) {
            return Some(Placement::Docked(side));
        }
    }

    [
        (DockSide::Left, pos.x - workspace.left()),
        (DockSide::Right, workspace.right() - pos.x),
        (DockSide::Top, pos.y - workspace.top()),
        (DockSide::Bottom, workspace.bottom() - pos.y),
    ]
    .into_iter()
    .filter(|&(_, distance)| distance < 24.0)
    .min_by(|a, b| a.1.total_cmp(&b.1))
    .map_or(Some(Placement::Floating), |(side, _)| {
        Some(Placement::Docked(side))
    })
}

fn dock_preview(
    ctx: &egui::Context,
    side: DockSide,
    workspace: Rect,
    docks: &[Option<Rect>; 4],
) -> Rect {
    if let Some(rect) = docks[side.index()] {
        return rect;
    }

    let available = DockSide::ALL
        .into_iter()
        .take_while(|&previous| previous != side)
        .fold(workspace, |rect, previous| {
            docks[previous.index()].map_or(rect, |dock| previous.remaining_rect(rect, dock))
        });
    let size = egui::containers::panel::PanelState::load(ctx, Id::new(side.id()))
        .map(|state| match side {
            DockSide::Left | DockSide::Right => state.size().x,
            DockSide::Top | DockSide::Bottom => state.size().y,
        })
        .unwrap_or_else(|| side.default_size());
    side.dock_rect(available, size)
}

fn paint_drag_overlay(
    ctx: &egui::Context,
    workspace: Rect,
    docks: &[Option<Rect>; 4],
    guide: &[(Placement, Rect)],
    kind: PanelKind,
    hovered: Option<(Pos2, Placement)>,
    viewport: Rect,
) {
    let painter = ctx
        .layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            Id::new("studio_docking_preview"),
        ))
        .with_clip_rect(workspace);
    let preview = match hovered {
        Some((_, Placement::Docked(side))) => Some(dock_preview(ctx, side, workspace, docks)),
        Some((_, Placement::Center)) => Some(viewport),
        _ => None,
    };
    if let Some(rect) = preview
        .map(|rect| rect.shrink(2.0))
        .filter(Rect::is_positive)
    {
        painter.rect_filled(rect, 5.0, ACCENT.gamma_multiply(0.18));
        painter.rect_stroke(rect, 5.0, Stroke::new(2.0, ACCENT), StrokeKind::Inside);
    }

    for &(placement, rect) in guide {
        let selected = hovered.is_some_and(|(_, target)| target == placement);
        let fill = if selected { ACCENT } else { SURFACE };
        let ink = if selected { Color32::WHITE } else { INK };
        let border = if selected { ACCENT } else { BORDER_STRONG };
        painter.rect_filled(
            rect.translate(vec2(0.0, 2.0)),
            7.0,
            Color32::from_black_alpha(42),
        );
        painter.rect_filled(rect, 7.0, fill);
        painter.rect_stroke(rect, 7.0, Stroke::new(1.0, border), StrokeKind::Inside);

        let icon = Rect::from_center_size(rect.center(), vec2(0.52, 0.40) * rect.width());
        let stroke = Stroke::new(1.4, ink);
        painter.rect_stroke(icon, 2.0, stroke, StrokeKind::Inside);
        match placement {
            Placement::Docked(side) => {
                let content = icon.shrink(2.5);
                painter.rect_filled(side.dock_rect(content, rect.width() * 0.13), 1.0, ink);
            }
            Placement::Center => {
                painter.rect_filled(icon.shrink(2.5), 1.0, ink);
            }
            Placement::Floating => {
                let window = Rect::from_center_size(icon.center(), icon.size() * 0.52);
                painter.rect_stroke(window, 1.0, stroke, StrokeKind::Inside);
            }
        }
    }

    if let Some((pos, placement)) = hovered {
        let action = match placement {
            Placement::Docked(side) if docks[side.index()].is_some() => "Add to dock as tab",
            _ => placement.label(),
        };
        let text = painter.layout_no_wrap(
            format!("{} · {action}", kind.title()),
            egui::FontId::proportional(12.0),
            Color32::WHITE,
        );
        let padding = vec2(9.0, 5.0);
        let size = text.size() + padding * 2.0;
        let mut origin = pos + vec2(14.0, 16.0);
        if origin.x + size.x > workspace.right() - 4.0 {
            origin.x = (pos.x - size.x - 12.0).max(workspace.left() + 4.0);
        }
        if origin.y + size.y > workspace.bottom() - 4.0 {
            origin.y = (pos.y - size.y - 12.0).max(workspace.top() + 4.0);
        }
        painter.rect_filled(Rect::from_min_size(origin, size), 6.0, INK);
        painter.galley(origin + padding, text, Color32::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropping_into_an_occupied_side_creates_a_tab_and_activates_it() {
        let mut layout = StudioLayout::default();
        layout.panels[PanelKind::Properties.index()].placement = Placement::Docked(DockSide::Right);

        let workspace = Rect::from_min_size(Pos2::ZERO, egui::Vec2::new(1000.0, 700.0));
        layout.move_panel(
            PanelKind::Explorer,
            Placement::Docked(DockSide::Right),
            workspace.center(),
            workspace,
        );
        assert_eq!(
            layout.tabs_on(DockSide::Right, |_| true),
            vec![PanelKind::Explorer, PanelKind::Properties]
        );
        assert_eq!(
            layout.active[DockSide::Right.index()],
            Some(PanelKind::Explorer)
        );
        assert!(layout.tabs_on(DockSide::Left, |_| true).is_empty());
    }

    #[test]
    fn floating_positions_keep_the_tab_reachable_and_can_be_redocked() {
        let mut layout = StudioLayout::default();
        let workspace = Rect::from_min_size(Pos2::new(0.0, 50.0), egui::Vec2::new(800.0, 600.0));
        layout.move_panel(
            PanelKind::Output,
            Placement::Floating,
            Pos2::new(1200.0, 900.0),
            workspace,
        );
        let output = layout.panels[PanelKind::Output.index()];
        assert_eq!(output.placement, Placement::Floating);
        assert!(workspace.contains(output.float_pos));
        layout.move_panel(
            PanelKind::Output,
            Placement::Docked(DockSide::Top),
            workspace.center(),
            workspace,
        );
        assert_eq!(
            layout.tabs_on(DockSide::Top, |_| true),
            vec![PanelKind::Output]
        );
    }

    #[test]
    fn hidden_and_unavailable_tabs_do_not_occupy_a_dock() {
        let mut layout = StudioLayout::default();
        layout.panels[PanelKind::Explorer.index()].visible = false;
        assert!(layout.tabs_on(DockSide::Left, |_| true).is_empty());
        assert!(
            layout
                .tabs_on(DockSide::Bottom, |kind| kind != PanelKind::Output)
                .is_empty()
        );
        assert_eq!(
            layout.tabs_on(DockSide::Bottom, |_| true),
            vec![PanelKind::Output]
        );
    }
    fn frame(
        ctx: &egui::Context,
        layout: &mut StudioLayout,
        events: Vec<egui::Event>,
    ) -> LayoutResult {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 700.0));
        frame_at_size(ctx, layout, screen, events)
    }

    fn frame_at_size(
        ctx: &egui::Context,
        layout: &mut StudioLayout,
        screen: Rect,
        events: Vec<egui::Event>,
    ) -> LayoutResult {
        let mut result = None;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                crate::studio::ui::visuals::prepare_editor(ctx);
                let draw = |kind: PanelKind, ui: &mut egui::Ui| {
                    ui.label(kind.title());
                    None
                };
                result = Some(layout.show(ctx, screen, |_| true, draw));
                layout.show_center(ctx, draw);
            },
        );
        result.unwrap()
    }

    #[test]
    fn default_docks_leave_a_bounded_center_for_the_viewport() {
        let ctx = egui::Context::default();
        let mut layout = StudioLayout::default();
        for size in [vec2(1100.0, 700.0), vec2(580.0, 410.0)] {
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            frame_at_size(&ctx, &mut layout, screen, vec![]);
            let result = frame_at_size(&ctx, &mut layout, screen, vec![]);
            assert!(result.is_shown(PanelKind::Explorer));
            assert!(result.is_shown(PanelKind::Properties));
            assert!(result.is_shown(PanelKind::Output));
            let viewport_tab = tab_center(&ctx, PanelKind::Viewport);
            assert!(result.rects.iter().all(|rect| !rect.contains(viewport_tab)));
            let [output, explorer, properties] = result.rects.as_slice() else {
                panic!("expected Output, Explorer, and Properties");
            };
            assert!(explorer.right() < properties.left());
            assert!(explorer.bottom() <= output.top() + 1.0);
            assert!(properties.bottom() <= output.top() + 1.0);
            assert!((output.width() - screen.width()).abs() <= 1.0);
        }
    }

    #[test]
    fn viewport_can_float_dock_as_a_tab_and_be_restored_after_closing() {
        let ctx = egui::Context::default();
        let mut layout = StudioLayout::default();
        let kind = PanelKind::Viewport;
        let index = kind.index();

        frame(&ctx, &mut layout, vec![]);
        frame(&ctx, &mut layout, vec![]);
        let viewport_tab = tab_center(&ctx, kind);
        let drop = Pos2::new(290.0, 340.0);
        frame(
            &ctx,
            &mut layout,
            vec![
                egui::Event::PointerMoved(viewport_tab),
                pointer_button(viewport_tab, true),
            ],
        );
        frame(&ctx, &mut layout, vec![egui::Event::PointerMoved(drop)]);
        frame(&ctx, &mut layout, vec![pointer_button(drop, false)]);
        assert_eq!(layout.panels[index].placement, Placement::Floating);

        frame(&ctx, &mut layout, vec![]);
        frame(&ctx, &mut layout, vec![]);
        let viewport_tab = tab_center(&ctx, kind);
        let explorer_tab = tab_center(&ctx, PanelKind::Explorer);
        frame(
            &ctx,
            &mut layout,
            vec![
                egui::Event::PointerMoved(viewport_tab),
                pointer_button(viewport_tab, true),
            ],
        );
        frame(
            &ctx,
            &mut layout,
            vec![egui::Event::PointerMoved(explorer_tab)],
        );
        frame(&ctx, &mut layout, vec![pointer_button(explorer_tab, false)]);
        assert_eq!(
            layout.panels[index].placement,
            Placement::Docked(DockSide::Left)
        );
        assert_eq!(
            layout.tabs_on(DockSide::Left, |_| true),
            vec![PanelKind::Explorer, kind]
        );

        frame(&ctx, &mut layout, vec![]);
        frame(&ctx, &mut layout, vec![]);
        let close = ctx
            .data(|data| data.get_temp::<Rect>(Id::new(("test_panel_close", kind.id()))))
            .unwrap()
            .center();
        frame(
            &ctx,
            &mut layout,
            vec![
                egui::Event::PointerMoved(close),
                pointer_button(close, true),
            ],
        );
        frame(&ctx, &mut layout, vec![pointer_button(close, false)]);
        assert!(!layout.panels[index].visible);

        layout.reveal_viewport();
        assert!(frame(&ctx, &mut layout, vec![]).is_shown(kind));
    }

    fn tab_center(ctx: &egui::Context, kind: PanelKind) -> Pos2 {
        ctx.data(|data| data.get_temp::<Rect>(Id::new(("test_panel_tab", kind.id()))))
            .unwrap()
            .center()
    }

    fn pointer_button(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    #[test]
    fn header_background_and_close_control_can_drag_the_panel() {
        let ctx = egui::Context::default();
        let mut layout = StudioLayout::default();
        layout.panels[PanelKind::Properties.index()].placement = Placement::Docked(DockSide::Right);

        let kind = PanelKind::Explorer;
        let header_rect = |widget| {
            ctx.data(|data| data.get_temp::<Rect>(Id::new((widget, kind.id()))))
                .unwrap()
        };
        let press = |layout: &mut StudioLayout, pos| {
            frame(
                &ctx,
                layout,
                vec![egui::Event::PointerMoved(pos), pointer_button(pos, true)],
            );
        };

        frame(&ctx, &mut layout, vec![]);
        frame(&ctx, &mut layout, vec![]);
        let background = header_rect("test_panel_header").center();
        let title = header_rect("test_panel_tab");
        let close = header_rect("test_panel_close");
        assert!((title.center().y - close.center().y).abs() <= 1.0);
        assert!(close.left() > title.right());
        assert!(!header_rect("test_panel_tab").contains(background));
        assert!(!header_rect("test_panel_close").contains(background));
        press(&mut layout, background);
        let float_drop = Pos2::new(390.0, 280.0);
        let drag = frame(
            &ctx,
            &mut layout,
            vec![egui::Event::PointerMoved(float_drop)],
        );
        assert!(drag.dragging);
        frame(&ctx, &mut layout, vec![pointer_button(float_drop, false)]);
        assert_eq!(layout.panels[kind.index()].placement, Placement::Floating);

        frame(&ctx, &mut layout, vec![]);
        frame(&ctx, &mut layout, vec![]);
        let close = header_rect("test_panel_close").center();
        press(&mut layout, close);
        let right_dock = tab_center(&ctx, PanelKind::Properties);
        let drag = frame(
            &ctx,
            &mut layout,
            vec![egui::Event::PointerMoved(right_dock)],
        );
        assert!(drag.dragging);
        frame(&ctx, &mut layout, vec![pointer_button(right_dock, false)]);
        assert_eq!(
            layout.panels[kind.index()].placement,
            Placement::Docked(DockSide::Right)
        );
        assert!(layout.panels[kind.index()].visible);

        frame(&ctx, &mut layout, vec![]);
        frame(&ctx, &mut layout, vec![]);
        let close = header_rect("test_panel_close").center();
        press(&mut layout, close);
        frame(&ctx, &mut layout, vec![pointer_button(close, false)]);
        assert!(!layout.panels[kind.index()].visible);
    }

    #[test]
    fn pointer_drag_floats_a_tab_and_docks_it_with_an_existing_panel() {
        let ctx = egui::Context::default();
        let mut layout = StudioLayout::default();
        layout.panels[PanelKind::Properties.index()].placement = Placement::Docked(DockSide::Right);

        frame(&ctx, &mut layout, vec![]);
        frame(&ctx, &mut layout, vec![]);
        let start = tab_center(&ctx, PanelKind::Explorer);
        let float_drop = Pos2::new(390.0, 280.0);
        frame(
            &ctx,
            &mut layout,
            vec![
                egui::Event::PointerMoved(start),
                pointer_button(start, true),
            ],
        );
        let dragging = frame(
            &ctx,
            &mut layout,
            vec![egui::Event::PointerMoved(float_drop)],
        );
        assert!(
            dragging.dragging,
            "moving a pressed tab should start a drag"
        );
        frame(&ctx, &mut layout, vec![pointer_button(float_drop, false)]);
        assert_eq!(
            layout.panels[PanelKind::Explorer.index()].placement,
            Placement::Floating
        );

        frame(&ctx, &mut layout, vec![]);
        let visible = frame(&ctx, &mut layout, vec![]);
        assert!(visible.shown[PanelKind::Explorer.index()]);
        let float_tab = tab_center(&ctx, PanelKind::Explorer);
        let right_dock = tab_center(&ctx, PanelKind::Properties);
        frame(
            &ctx,
            &mut layout,
            vec![
                egui::Event::PointerMoved(float_tab),
                pointer_button(float_tab, true),
            ],
        );
        let dragging = frame(
            &ctx,
            &mut layout,
            vec![egui::Event::PointerMoved(right_dock)],
        );
        assert!(dragging.dragging, "a floating panel's tab should also drag");
        frame(&ctx, &mut layout, vec![pointer_button(right_dock, false)]);
        assert_eq!(
            layout.tabs_on(DockSide::Right, |_| true),
            vec![PanelKind::Explorer, PanelKind::Properties]
        );
        assert_eq!(
            layout.active[DockSide::Right.index()],
            Some(PanelKind::Explorer)
        );

        frame(&ctx, &mut layout, vec![]);
        frame(&ctx, &mut layout, vec![]);
        let properties_tab = tab_center(&ctx, PanelKind::Properties);
        frame(
            &ctx,
            &mut layout,
            vec![egui::Event::PointerMoved(properties_tab)],
        );
        frame(
            &ctx,
            &mut layout,
            vec![pointer_button(properties_tab, true)],
        );
        let visible = frame(
            &ctx,
            &mut layout,
            vec![pointer_button(properties_tab, false)],
        );
        assert!(visible.shown[PanelKind::Properties.index()]);
        assert!(!visible.shown[PanelKind::Explorer.index()]);
    }

    #[test]
    fn docking_accepts_panel_bodies_and_workspace_edges() {
        let workspace = Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 700.0));
        let mut docks = [None; 4];
        docks[DockSide::Right.index()] = Some(Rect::from_min_max(
            Pos2::new(800.0, 0.0),
            Pos2::new(1000.0, 600.0),
        ));
        let guide = dock_guide(workspace, workspace);
        assert_eq!(
            target_at(Pos2::new(820.0, 50.0), workspace, &docks, &guide),
            Some(Placement::Docked(DockSide::Right))
        );
        assert_eq!(
            target_at(Pos2::new(5.0, 50.0), workspace, &docks, &guide),
            Some(Placement::Docked(DockSide::Left))
        );
        assert_eq!(
            target_at(Pos2::new(350.0, 250.0), workspace, &docks, &guide),
            Some(Placement::Floating)
        );
        assert!(target_at(Pos2::new(350.0, -10.0), workspace, &docks, &guide).is_none());
    }

    #[test]
    fn docking_guide_and_empty_dock_preview_follow_the_available_viewport() {
        let ctx = egui::Context::default();
        let workspace = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0));
        let top = DockSide::Top.dock_rect(workspace, 180.0);
        let viewport = DockSide::Top.remaining_rect(workspace, top);
        let mut docks = [None; 4];
        docks[DockSide::Top.index()] = Some(top);
        let guide = dock_guide(workspace, viewport);

        assert_eq!(
            target_at(viewport.center(), workspace, &docks, &guide),
            Some(Placement::Floating)
        );
        for (placement, tile) in guide {
            assert!(viewport.contains_rect(tile));
            assert_eq!(
                target_at(tile.center(), workspace, &docks, &guide),
                Some(placement)
            );
        }
        assert_eq!(
            dock_preview(&ctx, DockSide::Left, workspace, &docks),
            DockSide::Left.dock_rect(viewport, DockSide::Left.default_size())
        );
    }
}
