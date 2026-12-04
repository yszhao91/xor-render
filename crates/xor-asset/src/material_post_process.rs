//! 单一XMT的PostProcess用途；仍复用原Module编译、wire和已证明的Cook来源。
mod artifact;
mod contract;
mod program;
mod publication;
mod view;
pub use view::{ScenePostViewUniform, SCENE_POST_VIEW_BYTES, SCENE_POST_VIEW_WGSL};
#[cfg(test)]
mod tests;
pub use artifact::PostProcessMaterialArtifact;
pub use program::PostProcessMaterialProgram;
pub use publication::MAX_POST_PROCESS_PROGRAM_BYTES;
