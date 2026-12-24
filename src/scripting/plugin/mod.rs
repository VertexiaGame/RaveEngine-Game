pub mod collisions;
pub(crate) mod detectors;
pub mod lifecycle;
pub(crate) mod player_life;
pub mod players;
pub mod plugin;
pub mod services;
#[cfg(test)]
pub mod tests;
pub use plugin::ScriptingPlugin;
pub use lifecycle::*;
pub use collisions::*;
pub use players::*;
pub use services::*;
