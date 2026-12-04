//! E36 独立数值门禁与真实生产 GPU 观察；实现/画质/性能分别判定。
use super::*;
use crate::canvas_wgpu::CanvasRenderError;

mod binding_cache;
mod bounded;
mod brdf;
mod budget;
mod capture;
mod capture_projection;
mod cold_package;
mod convolution;
mod cook_limits;
mod device_epoch;
mod entries;
mod experiment;
mod fixtures;
mod gates;
mod joint_occlusion;
mod lifetime;
mod log_transactions;
mod oracle;
mod production_policy;
mod projection;
mod range;
mod scalar;
mod source;
mod source_quality;
mod state;
mod support;
mod upload_rows;

mod dfg_submission;
