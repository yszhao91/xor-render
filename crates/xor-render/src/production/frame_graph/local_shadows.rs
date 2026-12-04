//! 局部影实际Target/Visibility票据目录；所有者仍归原各账本。
mod access;
mod api;
mod types;
pub use types::{
    LocalShadowGraphBuffer, LocalShadowGraphLayout, LocalShadowGraphTexture, LocalShadowGraphView,
};

// 自动流送在所有既有域之后重接同一完整图。
pub(in crate::production::frame_graph) use access::extend as extend_for_texture_streaming;
