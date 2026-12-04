//! 共享帧入口装配；常规增量与完整恢复各自保持纯计划和提交边界。
mod encoding;
mod layers;
mod normal;
mod output_consumer;
mod recovery;
mod resources;
mod state;
mod texture_streaming;
mod tracked;

use state::SceneFrame;
