//! 仅ignored的真实DFG提交诊断；不能作为整Canvas成本的因果结论。
use super::*;
use crate::canvas_wgpu::{
    scene::{environment::DfgSubmissionSentinel, gpu_timing::GpuFrameTimer},
    uploads::FrameUploadPool,
};

mod capture;
mod evidence;
mod model;
mod raw;
mod runner;
mod sample;
mod statistics;
mod submission;
mod validation;

#[test]
#[ignore = "真实GPU release：原DFG2stripe的一次/两次提交，On/Off×BackToBack/Paced各16对ABBA"]
fn original_dfg_two_stripes_submission_boundary_keeps_lut_and_completion() {
    runner::run();
}
