use super::{
    ActiveScriptEditor, UiQueries, UiResources, UiStateResources, assets::StudioTextures,
    components, visuals as theme,
};
use crate::scripting::ecs::{LocalScript, ModuleScript, ServerScript};
use bevy::prelude::*;
use bevy_egui::egui;

mod completion;
mod symbols;

#[derive(Clone, Default)]
struct ScriptDiagnostics {
    last_change: Option<f64>,
    source: String,
    error: Option<String>,
    line_numbers: Option<(usize, String)>,
}

impl ScriptDiagnostics {
    fn check(&mut self, source: &str, time: f64) {
        if self.source != source {
            self.source = source.to_owned();
            self.last_change = Some(time);
        }
        if self
            .last_change
            .is_some_and(|last_change| time - last_change >= 0.8)
        {
            self.last_change = None;
            self.error = mlua::chunk::Compiler::default()
                .compile(&self.source)
                .err()
                .map(|error| {
                    let message = error.to_string();
                    if let Some((line, details)) = message
                        .strip_prefix("[string ")
                        .and_then(|message| message.split_once(':'))
                        .and_then(|(_, remainder)| remainder.split_once(':'))
                    {
                        format!("Line {}: {}", line.trim(), details.trim())
                    } else {
                        message
                    }
                });
        }
    }
}

#[allow(deprecated)]
pub(super) fn draw_script_editor(
    ctx: &egui::Context,
    ui_res: &mut UiResources,
    ui_state: &mut UiStateResources,
    queries: &UiQueries,
    icons: &StudioTextures,
    layout: &mut super::layout::StudioLayout,
) {
    let editor = &mut ui_state.active_editor;
    editor.open_entities.retain(|&entity| {
        queries.explorer_query.get(entity).is_ok_and(
            |(_, _, _, _, _, server, local, module, ..)| {
                server.is_some() || local.is_some() || module.is_some()
            },
        )
    });
    if editor
        .entity
        .is_some_and(|entity| !editor.open_entities.contains(&entity))
    {
        editor.entity = editor.open_entities.last().copied();
    }
    if editor.open_entities.is_empty() {
        return;
    }

    let tabs = egui::Panel::top("studio_document_tabs")
        .frame(components::chrome_frame())
        .show(ctx, |ui| {
            let action = draw_document_bar(ui, editor, queries, icons);
            components::divider(ui);
            action
        });
    if tabs.inner.show_viewport {
        layout.reveal_viewport();
    }
    if let Some(entity) = tabs.inner.close_tab {
        close_tab(editor, entity);
    }
    let Some(active) = editor.entity else {
        return;
    };

    let Ok((_, _, _, _, _, server, local, module, ..)) = queries.explorer_query.get(active) else {
        return;
    };
    let Some(original) = server
        .map(|script| script.code.as_str())
        .or_else(|| local.map(|script| script.code.as_str()))
        .or_else(|| module.map(|script| script.code.as_str()))
    else {
        return;
    };
    let mut source = original.to_owned();
    let diagnostics_id = egui::Id::new(("studio_script_diagnostics", active));
    let mut diagnostics: ScriptDiagnostics = ctx
        .data(|data| data.get_temp(diagnostics_id))
        .unwrap_or_default();
    diagnostics.check(&source, ctx.input(|input| input.time));

    let code_id = egui::Id::new(("studio_script_code", active));
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(theme::SURFACE))
        .show(ctx, |ui| {
            if let Some(error) = &diagnostics.error {
                egui::Frame::NONE
                    .fill(theme::ERROR_LIGHT)
                    .inner_margin(egui::Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(error).color(theme::ERROR));
                    });
            }
            draw_code(ui, code_id, &mut source, &mut diagnostics.line_numbers);
        });
    ctx.data_mut(|data| data.insert_temp(diagnostics_id, diagnostics));

    let (save, close) = ctx.input(|input| {
        let shortcut = input.modifiers.ctrl || input.modifiers.command;
        (
            shortcut && input.key_pressed(egui::Key::S),
            shortcut && input.key_pressed(egui::Key::W),
        )
    });
    if save || tabs.inner.save {
        ctx.memory_mut(|memory| memory.surrender_focus(code_id));
    }
    if close {
        close_tab(editor, active);
    }
    if source != original {
        if let Ok(mut commands) = ui_res.commands.get_entity(active) {
            if let Some(script) = server {
                commands.insert(ServerScript {
                    code: source,
                    enabled: script.enabled,
                    started: false,
                    running_code: String::new(),
                });
            } else if let Some(script) = local {
                commands.insert(LocalScript {
                    code: source,
                    enabled: script.enabled,
                    started: false,
                    running_code: String::new(),
                });
            } else {
                commands.insert(ModuleScript { code: source });
            }
        }
    }
}

fn draw_code(
    ui: &mut egui::Ui,
    id: egui::Id,
    source: &mut String,
    numbers: &mut Option<(usize, String)>,
) {
    let completion = completion::EditorCompletion::begin(ui.ctx(), id, source);
    let code_font = egui::TextStyle::Monospace.resolve(ui.style());
    let syntax = egui_extras::syntax_highlighting::CodeTheme::from_memory(ui.ctx(), ui.style())
        .with_font_id(code_font.clone());
    let mut highlight = |ui: &egui::Ui, buffer: &dyn egui::TextBuffer, _wrap_width: f32| {
        let job = egui_extras::syntax_highlighting::highlight(
            ui.ctx(),
            ui.style(),
            &syntax,
            buffer.as_str(),
            "lua",
        );
        ui.fonts_mut(|fonts| fonts.layout_job(job))
    };
    egui::ScrollArea::both()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        let gutter = line_numbers(numbers, source.split('\n').count());
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(gutter)
                                    .font(code_font.clone())
                                    .color(theme::MUTED),
                            )
                            .extend(),
                        );
                        components::toolbar_separator(ui);
                        let output = egui::TextEdit::multiline(source)
                            .id(id)
                            .font(code_font.clone())
                            .code_editor()
                            .margin(egui::Margin::ZERO)
                            .frame(egui::Frame::NONE)
                            .desired_width(f32::INFINITY)
                            .layouter(&mut highlight)
                            .show(ui);
                        completion.finish(ui, id, source, output, &code_font);
                    });
                });
        });
}

fn close_tab(editor: &mut ActiveScriptEditor, entity: Entity) {
    editor.open_entities.retain(|&tab| tab != entity);
    if editor.entity == Some(entity) {
        editor.entity = editor.open_entities.last().copied();
    }
}

#[derive(Default)]
struct EditorBarResponse {
    close_tab: Option<Entity>,
    save: bool,
    show_viewport: bool,
}

fn draw_document_bar(
    ui: &mut egui::Ui,
    editor: &mut super::ActiveScriptEditor,
    queries: &UiQueries,
    icons: &StudioTextures,
) -> EditorBarResponse {
    let mut response = EditorBarResponse::default();
    components::chrome_frame()
        .inner_margin(egui::Margin::symmetric(6, 4))
        .show(ui, |ui| {
            let width = ui.available_width();
            let compact = width < 310.0;
            ui.horizontal_wrapped(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(
                        if compact || editor.entity.is_none() {
                            width
                        } else {
                            width - 146.0
                        },
                        theme::CONTROL_HEIGHT,
                    ),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::ScrollArea::horizontal()
                            .id_salt("studio_script_tabs")
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    if ui
                                        .add(components::tab("Viewport", editor.entity.is_none()))
                                        .clicked()
                                    {
                                        editor.entity = None;
                                        response.show_viewport = true;
                                    }
                                    for &entity in &editor.open_entities {
                                        let (name, icon) = queries
                                            .explorer_query
                                            .get(entity)
                                            .map(
                                                |(
                                                    _,
                                                    name,
                                                    _,
                                                    _,
                                                    _,
                                                    _,
                                                    local,
                                                    module,
                                                    _,
                                                    _,
                                                    _,
                                                    _,
                                                )| {
                                                    let icon = if module.is_some() {
                                                        icons.modulescript_tex
                                                    } else if local.is_some() {
                                                        icons.localscript_tex
                                                    } else {
                                                        icons.script_tex
                                                    };
                                                    (name.as_str(), icon)
                                                },
                                            )
                                            .unwrap_or(("Script", icons.script_tex));
                                        ui.push_id(entity, |ui| {
                                            let tab = egui::Button::image_and_text(
                                                (icon, egui::vec2(14.0, 14.0)),
                                                name,
                                            )
                                            .selected(editor.entity == Some(entity))
                                            .frame_when_inactive(editor.entity == Some(entity))
                                            .image_tint_follows_text_color(false)
                                            .truncate();
                                            if ui
                                                .add_sized([108.0, theme::CONTROL_HEIGHT], tab)
                                                .on_hover_text(name)
                                                .clicked()
                                            {
                                                editor.entity = Some(entity);
                                            }
                                            if ui
                                                .add(
                                                    egui::Button::new("×")
                                                        .frame_when_inactive(false),
                                                )
                                                .on_hover_text(format!("Close {name}"))
                                                .clicked()
                                            {
                                                response.close_tab = Some(entity);
                                            }
                                        });
                                    }
                                });
                            });
                    },
                );
                if editor.entity.is_some() {
                    response.save = ui
                        .button("Save")
                        .on_hover_text("Apply script edits (Ctrl+S)")
                        .clicked();
                    if ui
                        .add(egui::Button::new("Close Editor").frame_when_inactive(false))
                        .clicked()
                    {
                        editor.entity = None;
                        editor.open_entities.clear();
                    }
                }
            });
        });
    response
}

pub(crate) fn line_numbers(cache: &mut Option<(usize, String)>, total_lines: usize) -> &str {
    if cache
        .as_ref()
        .map_or(true, |cached| cached.0 != total_lines)
    {
        let max_digit_width = total_lines.to_string().len();
        let mut text = String::with_capacity(total_lines * (max_digit_width + 1));
        for line in 1..=total_lines {
            text.push_str(&format!("{:>width$}\n", line, width = max_digit_width));
        }
        *cache = Some((total_lines, text));
    }
    cache.as_ref().unwrap().1.as_str()
}

#[cfg(test)]
mod tests {
    use super::{draw_code, line_numbers};
    use bevy_egui::egui;

    fn key_event(key: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    #[test]
    fn completes_a_script_member_with_keyboard_and_undoes_the_edit() {
        let ctx = egui::Context::default();
        let id = egui::Id::new("test_script");
        let mut source = "local title = \"☀\"\nColor3".to_owned();
        let mut numbers = None;
        ctx.memory_mut(|memory| memory.request_focus(id));
        let mut frame = |events| {
            let _ = ctx.run_ui(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ui| {
                    egui::CentralPanel::default().show_inside(ui, |ui| {
                        draw_code(ui, id, &mut source, &mut numbers);
                    });
                },
            );
            source.clone()
        };
        frame(Vec::new());
        frame(vec![egui::Event::Text(".from".into())]);
        frame(vec![key_event(egui::Key::ArrowDown, egui::Modifiers::NONE)]);
        assert!(
            frame(vec![key_event(egui::Key::Tab, egui::Modifiers::NONE)])
                .ends_with("Color3.fromHex")
        );
        assert!(
            frame(vec![key_event(egui::Key::Z, egui::Modifiers::COMMAND)]).ends_with("Color3.from")
        );
        frame(vec![egui::Event::Text("R".into())]);
        frame(vec![key_event(egui::Key::Escape, egui::Modifiers::NONE)]);
        assert!(
            frame(vec![key_event(egui::Key::Enter, egui::Modifiers::NONE)])
                .ends_with("Color3.fromR\n")
        );
        frame(vec![egui::Event::Text("pri".into())]);
        frame(Vec::new());
        let popup = ctx
            .memory(|memory| memory.area_rect(id.with("completion_popup")))
            .unwrap();
        let pos = popup.center();
        for pressed in [true, false] {
            frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
        }
        assert!(frame(Vec::new()).ends_with("\nprint"));
    }

    #[test]
    fn completes_the_whole_token_and_skips_luau_comments_and_strings() {
        use super::completion::EditorCompletion;

        for (initial, typed, expected) in [
            (
                "local title = \"☀\"\nreceivable()",
                "pr",
                "local title = \"☀\"\nprint()",
            ),
            ("--[=[\n", "pri", "--[=[\npri"),
            ("local message = [=[\n", "pri", "local message = [=[\npri"),
            (
                "game . Players",
                " : GetPlayerF",
                "game . Players : GetPlayerFromCharacter",
            ),
        ] {
            let ctx = egui::Context::default();
            let id = egui::Id::new("test_script");
            let caret = initial.find("receivable").unwrap_or(initial.len());
            let cursor = egui::text::CCursor::new(initial[..caret].chars().count());
            let mut state = egui::text_edit::TextEditState::default();
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::one(cursor)));
            state.store(&ctx, id);
            ctx.memory_mut(|memory| memory.request_focus(id));
            let mut source = initial.to_owned();
            let _ = ctx.run_ui(
                egui::RawInput {
                    events: vec![egui::Event::Text(typed.into())],
                    ..Default::default()
                },
                |ui| {
                    egui::CentralPanel::default().show_inside(ui, |ui| {
                        draw_code(ui, id, &mut source, &mut None);
                    });
                },
            );
            let _ = ctx.run_ui(
                egui::RawInput {
                    events: vec![key_event(egui::Key::Tab, egui::Modifiers::NONE)],
                    ..Default::default()
                },
                |ui| {
                    EditorCompletion::begin(ui.ctx(), id, &mut source);
                },
            );
            assert_eq!(source, expected);
        }
    }

    #[test]
    fn reuses_line_numbers_for_the_same_count() {
        let mut cache = None;
        let first_ptr = line_numbers(&mut cache, 12).as_ptr();
        let second_ptr = line_numbers(&mut cache, 12).as_ptr();

        assert_eq!(first_ptr, second_ptr);
        assert_eq!(
            cache.as_ref().unwrap().1,
            " 1\n 2\n 3\n 4\n 5\n 6\n 7\n 8\n 9\n10\n11\n12\n"
        );
    }

    #[test]
    fn rebuilds_line_numbers_when_the_count_changes() {
        let mut cache = None;
        line_numbers(&mut cache, 2);
        let text = line_numbers(&mut cache, 3);

        assert_eq!(text, "1\n2\n3\n");
        assert_eq!(cache.as_ref().unwrap().0, 3);
    }
}
