use bevy_egui::egui::{self, Color32, Id, Pos2, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelKind {
    Explorer,
    Properties,
    Output,
}

impl PanelKind {
    const ALL: [Self; 3] = [Self::Explorer, Self::Properties, Self::Output];

    fn index(self) -> usize {
        match self {
            Self::Explorer => 0,
            Self::Properties => 1,
            Self::Output => 2,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Explorer => "Explorer",
            Self::Properties => "Properties",
            Self::Output => "Output",
        }
    }

    fn id(self) -> &'static str {
        match self {
            Self::Explorer => "studio_explorer",
            Self::Properties => "studio_properties",
            Self::Output => "studio_output",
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Placement {
    Docked(DockSide),
    Floating,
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
}

#[derive(Clone)]
pub struct StudioLayout {
    panels: [PanelState; 3],
    active: [Option<PanelKind>; 4],
    dragging: Option<DraggedPanel>,
}

pub struct LayoutResult {
    pub rects: Vec<Rect>,
    shown: [bool; 3],
    pub dragging: bool,
}

impl LayoutResult {
    pub fn is_shown(&self, kind: PanelKind) -> bool {
        self.shown[kind.index()]
    }
}

#[derive(Clone, Copy)]
struct DockTarget {
    side: DockSide,
    hit_rect: Rect,
    preview: Rect,
    label: &'static str,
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

    fn tabs_on(&self, side: DockSide, output_available: bool) -> Vec<PanelKind> {
        PanelKind::ALL
            .into_iter()
            .filter(|kind| {
                let panel = self.panels[kind.index()];
                panel.visible
                    && panel.placement == Placement::Docked(side)
                    && (output_available || *kind != PanelKind::Output)
            })
            .collect()
    }

    fn tab_bar(&mut self, ui: &mut egui::Ui, tabs: &[PanelKind], active: &mut PanelKind) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for &kind in tabs {
                let response = ui
                    .push_id(kind.id(), |ui| {
                        ui.add(
                            egui::Button::selectable(*active == kind, kind.title())
                                .sense(egui::Sense::click_and_drag()),
                        )
                    })
                    .inner;
                #[cfg(test)]
                ui.ctx().data_mut(|data| {
                    data.insert_temp(Id::new(("test_panel_tab", kind.id())), response.rect)
                });
                if response.clicked() || response.drag_started() {
                    *active = kind;
                }
                if response.drag_started() {
                    self.dragging = Some(DraggedPanel { kind });
                }
                response.on_hover_text("Drag this tab to move or dock the panel");
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button("×")
                    .on_hover_text("Close panel (restore it from View)")
                    .clicked()
                {
                    self.panels[active.index()].visible = false;
                }
            });
        });
        ui.add_space(3.0);
        ui.separator();
        ui.add_space(4.0);
    }

    fn dock_panel(
        &mut self,
        ctx: &egui::Context,
        side: DockSide,
        output_available: bool,
        draw: &mut impl FnMut(PanelKind, &mut egui::Ui),
        shown: &mut [bool; 3],
    ) -> Option<Rect> {
        let tabs = self.tabs_on(side, output_available);
        if tabs.is_empty() {
            return None;
        }
        let mut active = self.active[side.index()]
            .filter(|kind| tabs.contains(kind))
            .unwrap_or(tabs[0]);
        let frame = egui::Frame::NONE
            .fill(Color32::from_rgb(250, 251, 252))
            .stroke(egui::Stroke::new(1.0, Color32::from_rgb(215, 220, 226)))
            .inner_margin(egui::Margin::symmetric(8, 6));
        let panel = match side {
            DockSide::Left => egui::Panel::left(side.id())
                .default_size(240.0)
                .min_size(150.0),
            DockSide::Right => egui::Panel::right(side.id())
                .default_size(260.0)
                .min_size(150.0),
            DockSide::Top => egui::Panel::top(side.id())
                .default_size(200.0)
                .min_size(100.0),
            DockSide::Bottom => egui::Panel::bottom(side.id())
                .default_size(220.0)
                .min_size(100.0),
        };
        #[allow(deprecated)]
        let response = panel.resizable(true).frame(frame).show(ctx, |ui| {
            ui.set_min_size(ui.available_size());
            self.tab_bar(ui, &tabs, &mut active);
            shown[active.index()] = true;
            ui.push_id(active.id(), |ui| draw(active, ui));
        });
        self.active[side.index()] = Some(active);
        Some(response.response.rect)
    }

    fn floating_panel(
        &mut self,
        ctx: &egui::Context,
        kind: PanelKind,
        workspace: Rect,
        draw: &mut impl FnMut(PanelKind, &mut egui::Ui),
        shown: &mut [bool; 3],
    ) -> Rect {
        let panel = self.panels[kind.index()];
        let pos = clamp_floating_position(panel.float_pos, workspace);
        let response = egui::Area::new(Id::new((kind.id(), "floating_area")))
            .order(egui::Order::Middle)
            .movable(false)
            .fixed_pos(pos)
            .constrain_to(workspace)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgb(250, 251, 252))
                    .stroke(egui::Stroke::new(1.0, Color32::from_rgb(167, 177, 190)))
                    .corner_radius(4.0)
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 4],
                        blur: 12,
                        spread: 0,
                        color: Color32::from_black_alpha(55),
                    })
                    .show(ui, |ui| {
                        egui::Resize::default()
                            .id(Id::new((kind.id(), "floating_size")))
                            .default_size(egui::vec2(320.0, 300.0))
                            .min_size(egui::vec2(180.0, 120.0))
                            .max_size(egui::vec2(
                                workspace.width().max(180.0),
                                workspace.height().max(120.0),
                            ))
                            .with_stroke(false)
                            .show(ui, |ui| {
                                let mut active = kind;
                                self.tab_bar(ui, &[kind], &mut active);
                                shown[kind.index()] = true;
                                ui.push_id(kind.id(), |ui| draw(kind, ui));
                            });
                    });
            });
        response.response.rect
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        workspace: Rect,
        output_available: bool,
        mut draw: impl FnMut(PanelKind, &mut egui::Ui),
    ) -> LayoutResult {
        let mut rects = Vec::new();
        let mut dock_rects = [None; 4];
        let mut shown = [false; 3];
        for side in DockSide::ALL {
            if let Some(rect) = self.dock_panel(ctx, side, output_available, &mut draw, &mut shown)
            {
                dock_rects[side.index()] = Some(rect);
                rects.push(rect);
            }
        }
        for kind in PanelKind::ALL {
            let panel = self.panels[kind.index()];
            if panel.visible
                && panel.placement == Placement::Floating
                && (output_available || kind != PanelKind::Output)
            {
                rects.push(self.floating_panel(ctx, kind, workspace, &mut draw, &mut shown));
            }
        }

        let was_dragging = self.dragging.is_some();
        if let Some(dragged) = self.dragging {
            let pointer = ctx.input(|input| input.pointer.latest_pos());
            let targets = dock_targets(workspace, &dock_rects);
            let target = pointer.and_then(|pos| target_at(pos, workspace, &dock_rects, &targets));
            paint_drag_overlay(ctx, dragged.kind, pointer, &targets, target);
            if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
                self.dragging = None;
            } else if ctx.input(|input| input.pointer.primary_released()) {
                if let Some(pos) = pointer {
                    self.finish_drag(
                        dragged.kind,
                        target.map(|target| target.side),
                        pos,
                        workspace,
                    );
                }
                self.dragging = None;
            } else if !ctx.input(|input| input.pointer.primary_down()) {
                self.dragging = None;
            }
        }
        LayoutResult {
            rects,
            shown,
            dragging: was_dragging,
        }
    }

    fn finish_drag(
        &mut self,
        kind: PanelKind,
        target: Option<DockSide>,
        pos: Pos2,
        workspace: Rect,
    ) {
        let panel = &mut self.panels[kind.index()];
        if let Some(side) = target {
            panel.placement = Placement::Docked(side);
            self.active[side.index()] = Some(kind);
        } else {
            panel.placement = Placement::Floating;
            panel.float_pos = clamp_floating_position(pos - egui::vec2(40.0, 14.0), workspace);
        }
    }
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

fn dock_targets(workspace: Rect, docks: &[Option<Rect>; 4]) -> Vec<DockTarget> {
    let center = workspace.center();
    let size = egui::vec2(34.0, 34.0);
    let offsets = [
        (DockSide::Left, egui::vec2(-46.0, 0.0), "←"),
        (DockSide::Right, egui::vec2(46.0, 0.0), "→"),
        (DockSide::Top, egui::vec2(0.0, -46.0), "↑"),
        (DockSide::Bottom, egui::vec2(0.0, 46.0), "↓"),
    ];
    let mut targets = Vec::new();
    for (side, offset, label) in offsets {
        let fallback = match side {
            DockSide::Left => Rect::from_min_max(
                workspace.min,
                egui::pos2(
                    workspace.left() + workspace.width() * 0.25,
                    workspace.bottom(),
                ),
            ),
            DockSide::Right => Rect::from_min_max(
                egui::pos2(
                    workspace.right() - workspace.width() * 0.25,
                    workspace.top(),
                ),
                workspace.max,
            ),
            DockSide::Top => Rect::from_min_max(
                workspace.min,
                egui::pos2(
                    workspace.right(),
                    workspace.top() + workspace.height() * 0.25,
                ),
            ),
            DockSide::Bottom => Rect::from_min_max(
                egui::pos2(
                    workspace.left(),
                    workspace.bottom() - workspace.height() * 0.25,
                ),
                workspace.max,
            ),
        };
        let preview = docks[side.index()].unwrap_or(fallback);
        targets.push(DockTarget {
            side,
            hit_rect: Rect::from_center_size(center + offset, size),
            preview,
            label,
        });
        let edge_center = match side {
            DockSide::Left => egui::pos2(workspace.left() + 24.0, center.y),
            DockSide::Right => egui::pos2(workspace.right() - 24.0, center.y),
            DockSide::Top => egui::pos2(center.x, workspace.top() + 24.0),
            DockSide::Bottom => egui::pos2(center.x, workspace.bottom() - 24.0),
        };
        targets.push(DockTarget {
            side,
            hit_rect: Rect::from_center_size(edge_center, size),
            preview,
            label,
        });
        if let Some(rect) = docks[side.index()] {
            targets.push(DockTarget {
                side,
                hit_rect: Rect::from_center_size(rect.center(), size),
                preview: rect,
                label: "+",
            });
        }
    }
    targets
}

fn target_at(
    pos: Pos2,
    workspace: Rect,
    docks: &[Option<Rect>; 4],
    targets: &[DockTarget],
) -> Option<DockTarget> {
    if let Some(target) = targets
        .iter()
        .rev()
        .find(|target| target.hit_rect.contains(pos))
    {
        return Some(*target);
    }
    for side in DockSide::ALL {
        if docks[side.index()].is_some_and(|rect| rect.contains(pos)) {
            return targets
                .iter()
                .find(|target| target.side == side && target.label == "+")
                .copied();
        }
    }
    if !workspace.contains(pos) {
        return None;
    }
    let side = if pos.x - workspace.left() < 24.0 {
        Some(DockSide::Left)
    } else if workspace.right() - pos.x < 24.0 {
        Some(DockSide::Right)
    } else if pos.y - workspace.top() < 24.0 {
        Some(DockSide::Top)
    } else if workspace.bottom() - pos.y < 24.0 {
        Some(DockSide::Bottom)
    } else {
        None
    }?;
    targets.iter().find(|target| target.side == side).copied()
}

fn paint_drag_overlay(
    ctx: &egui::Context,
    kind: PanelKind,
    pointer: Option<Pos2>,
    targets: &[DockTarget],
    selected: Option<DockTarget>,
) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        Id::new("studio_docking_preview"),
    ));
    if let Some(target) = selected {
        painter.rect_filled(
            target.preview,
            2.0,
            Color32::from_rgba_unmultiplied(69, 142, 220, 55),
        );
        painter.rect_stroke(
            target.preview.shrink(1.0),
            2.0,
            egui::Stroke::new(2.0, Color32::from_rgb(72, 147, 225)),
            egui::StrokeKind::Inside,
        );
    }
    for target in targets {
        let hovered = pointer.is_some_and(|pos| target.hit_rect.contains(pos));
        painter.rect_filled(
            target.hit_rect,
            5.0,
            if hovered {
                Color32::from_rgb(60, 132, 208)
            } else {
                Color32::from_rgb(62, 75, 91)
            },
        );
        painter.rect_stroke(
            target.hit_rect,
            5.0,
            egui::Stroke::new(1.0, Color32::from_rgb(210, 226, 241)),
            egui::StrokeKind::Inside,
        );
        painter.text(
            target.hit_rect.center(),
            egui::Align2::CENTER_CENTER,
            target.label,
            egui::FontId::proportional(19.0),
            Color32::WHITE,
        );
    }
    if let Some(pos) = pointer {
        let ghost = Rect::from_min_size(pos + egui::vec2(14.0, 16.0), egui::vec2(115.0, 26.0));
        painter.rect_filled(ghost, 4.0, Color32::from_rgb(55, 66, 80));
        painter.text(
            ghost.center(),
            egui::Align2::CENTER_CENTER,
            kind.title(),
            egui::FontId::proportional(13.0),
            Color32::WHITE,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropping_into_an_occupied_side_creates_a_tab_and_activates_it() {
        let mut layout = StudioLayout::default();
        let workspace = Rect::from_min_size(Pos2::ZERO, egui::Vec2::new(1000.0, 700.0));
        layout.finish_drag(
            PanelKind::Explorer,
            Some(DockSide::Right),
            workspace.center(),
            workspace,
        );
        assert_eq!(
            layout.tabs_on(DockSide::Right, true),
            vec![PanelKind::Explorer, PanelKind::Properties]
        );
        assert_eq!(
            layout.active[DockSide::Right.index()],
            Some(PanelKind::Explorer)
        );
        assert!(layout.tabs_on(DockSide::Left, true).is_empty());
    }

    #[test]
    fn floating_positions_keep_the_tab_reachable_and_can_be_redocked() {
        let mut layout = StudioLayout::default();
        let workspace = Rect::from_min_size(Pos2::new(0.0, 50.0), egui::Vec2::new(800.0, 600.0));
        layout.finish_drag(PanelKind::Output, None, Pos2::new(1200.0, 900.0), workspace);
        let output = layout.panels[PanelKind::Output.index()];
        assert_eq!(output.placement, Placement::Floating);
        assert!(workspace.contains(output.float_pos));
        layout.finish_drag(
            PanelKind::Output,
            Some(DockSide::Top),
            workspace.center(),
            workspace,
        );
        assert_eq!(layout.tabs_on(DockSide::Top, true), vec![PanelKind::Output]);
    }

    #[test]
    fn hidden_and_unavailable_tabs_do_not_occupy_a_dock() {
        let mut layout = StudioLayout::default();
        layout.panels[PanelKind::Explorer.index()].visible = false;
        assert!(layout.tabs_on(DockSide::Left, true).is_empty());
        assert!(layout.tabs_on(DockSide::Bottom, false).is_empty());
        assert_eq!(
            layout.tabs_on(DockSide::Bottom, true),
            vec![PanelKind::Output]
        );
    }
    fn frame(
        ctx: &egui::Context,
        layout: &mut StudioLayout,
        events: Vec<egui::Event>,
    ) -> LayoutResult {
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 700.0));
        let mut result = None;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                result = Some(layout.show(ctx, screen, true, |kind, ui| {
                    ui.label(kind.title());
                }));
            },
        );
        result.unwrap()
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
    fn pointer_drag_floats_a_tab_and_docks_it_with_an_existing_panel() {
        let ctx = egui::Context::default();
        let mut layout = StudioLayout::default();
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
        let right_dock = visible.rects[1].center();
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
            layout.tabs_on(DockSide::Right, true),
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
        let targets = dock_targets(workspace, &docks);
        assert_eq!(
            target_at(Pos2::new(820.0, 50.0), workspace, &docks, &targets).map(|t| t.side),
            Some(DockSide::Right)
        );
        assert_eq!(
            target_at(Pos2::new(5.0, 50.0), workspace, &docks, &targets).map(|t| t.side),
            Some(DockSide::Left)
        );
        assert!(target_at(Pos2::new(350.0, 250.0), workspace, &docks, &targets).is_none());
    }
}
