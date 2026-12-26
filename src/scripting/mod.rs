pub mod ecs;
pub(crate) mod remote_event;
pub mod output;
pub mod plugin;
pub mod runtime;
pub mod services;
#[cfg(test)]
pub mod tests;
pub mod userdata;
pub mod vm;
#[cfg(test)]
pub use tests::testing;

macro_rules! binding_names {
    ($group:ident { $($visibility:vis $binding:ident = $name:literal),+ $(,)? }) => {
        $($visibility const $binding: &str = $name;)+
        pub(crate) const $group: &[&str] = &[$($binding),+];
    };
}

pub(crate) use binding_names;
