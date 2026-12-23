use mlua::{AnyUserData, Lua, Table, UserData, UserDataFields};

const MEMBERS: &str = "__vertigo_members";

struct CollectMembers;

pub(crate) fn enable(lua: &Lua) {
    lua.set_app_data(CollectMembers);
}

pub(crate) fn register<T: UserData>(
    fields: &mut impl UserDataFields<T>,
    properties: impl IntoIterator<Item = &'static [&'static str]> + 'static,
    methods: impl IntoIterator<Item = &'static [&'static str]> + 'static,
) {
    fields.add_meta_field_with(MEMBERS, move |lua| {
        if lua.app_data_ref::<CollectMembers>().is_none() {
            return Ok(None);
        }
        lua.create_table_from(
            properties
                .into_iter()
                .flatten()
                .map(|&name| (name, false))
                .chain(methods.into_iter().flatten().map(|&name| (name, true))),
        )
        .map(Some)
    });
}

pub(crate) fn get(value: &AnyUserData) -> Option<Table> {
    value.metatable().ok()?.get(MEMBERS).ok()
}

macro_rules! instance_members {
    ($fields:expr, $methods:expr) => {
        fn add_fields<F: LuaUserDataFields<Self>>(fields: &mut F) {
            $crate::scripting::userdata::instance::register_members(fields, $fields, $methods);
        }
    };
}

pub(crate) use instance_members;
