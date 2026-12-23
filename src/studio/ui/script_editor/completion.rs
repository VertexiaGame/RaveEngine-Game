use super::symbols::{self, is_identifier_char};
use bevy_egui::egui::{self, Key, Modifiers, text::CCursorRange};
use std::ops::Range;

#[derive(Default)]
pub(super) struct EditorCompletion {
    active: Option<Suggestions>,
    edited: bool,
    navigated: bool,
}

#[derive(Clone, Default)]
struct Suggestions {
    caret: usize,
    token: Range<usize>,
    names: Vec<&'static str>,
    selected: usize,
}

impl EditorCompletion {
    pub(super) fn begin(ctx: &egui::Context, id: egui::Id, source: &mut String) -> Self {
        let active = ctx.data_mut(|data| data.remove_temp::<Suggestions>(id.with("completion")));
        if !ctx.memory(|memory| memory.has_focus(id)) {
            return Self::default();
        }
        let edited = ctx.input(|input| {
            input.events.iter().any(|event| {
                matches!(
                    event,
                    egui::Event::Text(_)
                        | egui::Event::Ime(egui::ImeEvent::Commit(_))
                        | egui::Event::Key {
                            key: Key::Backspace | Key::Delete,
                            pressed: true,
                            ..
                        }
                )
            })
        });
        let mut completion = Self {
            active,
            edited,
            navigated: false,
        };
        if let Some(active) = &mut completion.active {
            if ctx.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Escape)) {
                completion.active = None;
                completion.edited = false;
            } else if !edited {
                let (up, down) = ctx.input_mut(|input| {
                    (
                        input.count_and_consume_key(Modifiers::NONE, Key::ArrowUp),
                        input.count_and_consume_key(Modifiers::NONE, Key::ArrowDown),
                    )
                });
                let count = active.names.len();
                active.selected = (active.selected + count + down % count - up % count) % count;
                completion.navigated = up != down;
                if ctx.input(|input| input.key_pressed(Key::Tab) || input.key_pressed(Key::Enter))
                    && let Some(mut state) = egui::TextEdit::load_state(ctx, id)
                    && let Some(cursor) = state.cursor.char_range()
                    && active.is_current(source, cursor, active.selected)
                    && ctx.input_mut(|input| {
                        input.consume_key(Modifiers::NONE, Key::Tab)
                            || input.consume_key(Modifiers::NONE, Key::Enter)
                    })
                {
                    active.insert(source, cursor, active.selected, &mut state);
                    state.store(ctx, id);
                    completion.active = None;
                }
            }
        }
        completion
    }

    pub(super) fn finish(
        mut self,
        ui: &mut egui::Ui,
        id: egui::Id,
        source: &mut String,
        mut output: egui::text_edit::TextEditOutput,
        font: &egui::FontId,
    ) {
        let popup_id = id.with("completion_popup");
        let ctx = ui.ctx();
        let over_popup = self.active.is_some()
            && ctx
                .input(|input| input.pointer.interact_pos())
                .is_some_and(|pos| {
                    ctx.memory(|memory| memory.area_rect(popup_id))
                        .is_some_and(|rect| rect.contains(pos))
                });
        if !(output.response.has_focus() || over_popup) {
            return;
        }
        let Some(cursor) = output
            .cursor_range
            .or_else(|| output.state.cursor.char_range())
        else {
            return;
        };
        let active = if output.response.changed() {
            self.edited
                .then(|| Suggestions::at(source, cursor))
                .flatten()
        } else {
            self.active.take().filter(|active| active.at_caret(cursor))
        };
        let Some(active) = active else { return };
        let anchor = output
            .galley
            .pos_from_cursor(cursor.primary)
            .translate(output.galley_pos.to_vec2());
        if !output.text_clip_rect.intersects(anchor) {
            return;
        }

        let clicked = egui::Popup::new(popup_id, ctx.clone(), anchor, output.response.layer_id)
            .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
            .gap(2.0)
            .layout(egui::Layout::top_down_justified(egui::Align::Min))
            .show(|ui| {
                egui::ScrollArea::vertical()
                    .max_height(8.0 * super::theme::CONTROL_HEIGHT)
                    .show(ui, |ui| {
                        ui.set_min_width(150.0);
                        active.names.iter().enumerate().find_map(|(index, name)| {
                            let selected = index == active.selected;
                            let row = ui.selectable_label(
                                selected,
                                egui::RichText::new(*name).font(font.clone()),
                            );
                            if selected && self.navigated {
                                row.scroll_to_me(None);
                            }
                            row.clicked().then_some(index)
                        })
                    })
                    .inner
            })
            .and_then(|popup| popup.inner);
        if over_popup {
            output.response.request_focus();
        }
        if let Some(index) = clicked {
            if active.is_current(source, cursor, index) {
                active.insert(source, cursor, index, &mut output.state);
                output.state.store(ctx, id);
            }
            return;
        }

        ctx.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    tab: true,
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                },
            )
        });
        ctx.data_mut(|data| data.insert_temp(id.with("completion"), active));
    }
}

impl Suggestions {
    fn at(source: &str, cursor: CCursorRange) -> Option<Self> {
        if !cursor.is_empty() {
            return None;
        }
        let caret = cursor.primary.index;
        let offset = source
            .char_indices()
            .nth(caret)
            .map_or(source.len(), |(offset, _)| offset);
        let before = &source[..offset];
        let start = before.trim_end_matches(is_identifier_char).len();
        let prefix = &before[start..];
        if prefix.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        let left = before[..start].trim_end();
        let (receiver, methods_only) = match left.as_bytes().last() {
            Some(b'.') if !left.ends_with("..") => (Some(receiver(&left[..left.len() - 1])), false),
            Some(b':') if !left.ends_with("::") => (Some(receiver(&left[..left.len() - 1])), true),
            _ if !prefix.is_empty() => (None, false),
            _ => return None,
        };
        let suffix = &source[offset..];
        let end = offset + suffix.len() - suffix.trim_start_matches(is_identifier_char).len();
        let token = start..end;
        let mut names: Vec<_> = symbols::names(receiver, methods_only)
            .filter(|name| {
                *name != &source[token.clone()]
                    && name
                        .get(..prefix.len())
                        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
            })
            .collect();
        names.sort_unstable_by_key(|name| (!name.starts_with(prefix), *name));
        (!names.is_empty() && in_code(before)).then_some(Self {
            caret,
            token,
            names,
            selected: 0,
        })
    }

    fn at_caret(&self, cursor: CCursorRange) -> bool {
        cursor.is_empty() && self.caret == cursor.primary.index
    }

    fn is_current(&self, source: &str, cursor: CCursorRange, index: usize) -> bool {
        self.at_caret(cursor)
            && Self::at(source, cursor).is_some_and(|current| {
                current.token == self.token && current.names.contains(&self.names[index])
            })
    }

    fn insert(
        &self,
        source: &mut String,
        cursor: CCursorRange,
        index: usize,
        state: &mut egui::text_edit::TextEditState,
    ) {
        let name = self.names[index];
        let end = source[..self.token.start].chars().count() + name.len();
        let new_cursor = CCursorRange::one(egui::text::CCursor::new(end));
        let mut undoer = state.undoer();
        undoer.add_undo(&(cursor, source.clone()));
        source.replace_range(self.token.clone(), name);
        undoer.add_undo(&(new_cursor, source.clone()));
        state.set_undoer(undoer);
        state.cursor.set_char_range(Some(new_cursor));
    }
}

fn receiver(left: &str) -> &str {
    let end = left.trim_end();
    let mut remaining = end;
    loop {
        let start = remaining.trim_end_matches(is_identifier_char).len();
        let Some(previous) = remaining[..start]
            .trim_end()
            .strip_suffix('.')
            .map(str::trim_end)
            .filter(|previous| previous.ends_with(is_identifier_char))
        else {
            return &end[start..];
        };
        remaining = previous;
    }
}

fn in_code(mut text: &str) -> bool {
    while let Some(index) = text.find(['-', '\'', '"', '`', '[']) {
        text = &text[index..];
        let comment = text.starts_with("--");
        if comment {
            text = &text[2..];
        }
        if let Some(open) = text.strip_prefix('[') {
            let equals = open.len() - open.trim_start_matches('=').len();
            if let Some(body) = open[equals..].strip_prefix('[') {
                let close = format!("]{}]", "=".repeat(equals));
                let Some((_, rest)) = body.split_once(&close) else {
                    return false;
                };
                text = rest;
                continue;
            }
        }
        if comment {
            let Some((_, rest)) = text.split_once('\n') else {
                return false;
            };
            text = rest;
        } else {
            let delimiter = text.as_bytes()[0] as char;
            text = &text[1..];
            if matches!(delimiter, '\'' | '"' | '`') {
                let mut escaped = false;
                let Some(end) = text.find(|c| {
                    let closes = !escaped && c == delimiter;
                    escaped = !escaped && c == '\\';
                    closes
                }) else {
                    return false;
                };
                text = &text[end + 1..];
            }
        }
    }
    true
}
