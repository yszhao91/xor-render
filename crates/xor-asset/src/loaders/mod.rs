pub mod image_loader;
pub mod json_loader;
pub mod obj_loader;
pub mod ogg_loader;
pub mod text_loader;
pub mod toml_loader;
pub mod wav_loader;

pub use image_loader::ImageLoader;
pub use json_loader::JsonLoader;
pub use obj_loader::ObjLoader;
pub use ogg_loader::OggLoader;
pub use text_loader::TextLoader;
pub use toml_loader::TomlLoader;
pub use wav_loader::WavLoader;
