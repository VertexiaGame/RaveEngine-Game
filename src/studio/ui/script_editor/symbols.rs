use crate::scripting::{
    userdata::{instance::Instance, members},
    vm::{compiler::SCRIPT_BINDING, create_vm_with},
};
use bevy::prelude::Entity;
use mlua::{Table, Value};
use std::{
    collections::{HashMap, hash_map::Entry},
    sync::LazyLock,
};

const KEYWORDS: &str = "and break continue do else elseif end export false for function if in local nil not or repeat return then true type until while
    any boolean buffer never number string unknown";

static SYMBOLS: LazyLock<Symbols> = LazyLock::new(Symbols::load);

type Scope = HashMap<String, Symbol>;

#[derive(Default)]
struct Symbols {
    scopes: HashMap<usize, Scope>,
    globals: usize,
}

enum Symbol {
    Scope(usize),
    Function,
    Value,
}

impl Symbols {
    fn load() -> Self {
        let vm = create_vm_with(members::enable);
        let mut symbols = Self::default();
        symbols.globals = symbols.read_scope(vm.lua.globals(), false);
        let script = vm
            .lua
            .create_userdata(Instance {
                entity: Entity::PLACEHOLDER,
            })
            .unwrap();
        let script = symbols.read_value(Value::UserData(script));
        let globals = symbols.scopes.get_mut(&symbols.globals).unwrap();
        globals.insert(SCRIPT_BINDING.to_owned(), script);
        for keyword in KEYWORDS.split_ascii_whitespace() {
            globals.entry(keyword.to_owned()).or_insert(Symbol::Value);
        }
        symbols
    }

    fn read_scope(&mut self, table: Table, native: bool) -> usize {
        let id = table.to_pointer() as usize;
        if let Entry::Vacant(scope) = self.scopes.entry(id) {
            scope.insert(Scope::new());
            let members = table
                .pairs::<String, Value>()
                .flatten()
                .filter(|(name, _)| {
                    name.chars().next().is_some_and(|c| !c.is_ascii_digit())
                        && name.chars().all(is_identifier_char)
                })
                .map(|(name, value)| {
                    let symbol = if native && matches!(value, Value::Boolean(true)) {
                        Symbol::Function
                    } else {
                        self.read_value(value)
                    };
                    (name, symbol)
                })
                .collect();
            self.scopes.insert(id, members);
        }
        id
    }

    fn read_value(&mut self, value: Value) -> Symbol {
        match value {
            Value::Table(table) => Symbol::Scope(self.read_scope(table, false)),
            Value::Function(_) => Symbol::Function,
            Value::UserData(value) => members::get(&value).map_or(Symbol::Value, |table| {
                Symbol::Scope(self.read_scope(table, true))
            }),
            _ => Symbol::Value,
        }
    }

    fn scope(&self, receiver: Option<&str>) -> Option<&Scope> {
        let mut scope = &self.scopes[&self.globals];
        if let Some(receiver) = receiver {
            for segment in receiver.split('.') {
                let Symbol::Scope(id) = scope.get(segment.trim())? else {
                    return None;
                };
                scope = &self.scopes[id];
            }
        }
        Some(scope)
    }
}

pub(super) fn is_identifier_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

pub(super) fn names(
    receiver: Option<&str>,
    methods_only: bool,
) -> impl Iterator<Item = &'static str> {
    SYMBOLS
        .scope(receiver)
        .into_iter()
        .flatten()
        .filter(move |(_, symbol)| !methods_only || matches!(symbol, Symbol::Function))
        .map(|(name, _)| name.as_str())
}

#[cfg(test)]
mod tests {
    use super::names;

    #[test]
    fn reads_runtime_symbols_and_filters_native_methods() {
        for (receiver, methods_only, expected) in [
            (None, false, "require"),
            (Some("Enum.HumanoidStateType"), false, "Dead"),
            (Some("game.Workspace"), false, "Gravity"),
            (Some("game . Players"), true, "GetPlayers"),
            (Some("script"), true, "FindFirstChild"),
        ] {
            assert!(names(receiver, methods_only).any(|name| name == expected));
        }
        assert!(!names(Some("Players"), true).any(|name| name == "PlayerAdded"));
    }
}
