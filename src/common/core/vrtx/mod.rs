pub mod godot;
pub mod reader;
#[cfg(test)]
pub mod tests;
pub mod types;
pub mod writer;

pub use types::{
    EXPLICIT_TEXTURES_VERSION, FORMAT_VERSION, VrtxBrick, VrtxFileState, VrtxImage, VrtxLighting, VrtxMesh, VrtxPlayers,
    VrtxDetector, VrtxScript, VrtxSettings, VrtxSound, VrtxTexture, VrtxTool,
};

impl VrtxFileState {
    pub fn save_to_file(&self, path: &str) -> std::io::Result<()> {
        writer::save_to_file(self, path)
    }

    pub fn to_bytes(&self) -> std::io::Result<Vec<u8>> {
        writer::to_bytes(self)
    }

    pub fn load_from_file(path: &str) -> std::io::Result<Self> {
        reader::load_from_file(path)
    }
}
