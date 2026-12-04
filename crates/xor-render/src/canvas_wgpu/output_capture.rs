//! 有界离屏输出；同帧实际附件、原提交协议与原target账本共同保护读回。
mod api;
mod channels;
mod codecs;
mod encoding;
mod error;
mod layout;
mod metadata;
mod owner;
mod planning;
mod publication;
mod readback;
mod submission;
#[cfg(test)]
mod tests;
pub use channels::{CanvasCaptureChannels, CanvasCaptureRequest};
pub use error::CanvasCaptureError;
pub use owner::{CanvasCapturedFrame, CanvasFrameCapture};

#[cfg(test)]
pub(in crate::canvas_wgpu) use codecs::tests::decode_exr;
