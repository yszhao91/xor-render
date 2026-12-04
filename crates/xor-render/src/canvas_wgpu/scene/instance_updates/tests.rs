//! 前置拆分的容量与兼容合同；真实 GPU commit 对照由根统一执行。
mod compatibility;

use super::staging;
use crate::canvas_wgpu::CanvasRenderError;

#[test]
fn field_staging_uses_admitted_actual_cost_and_excludes_frame() {
    assert_eq!(staging::instance_bytes(0, 0, 0, 0).unwrap(), 0);
    assert_eq!(
        staging::instance_bytes(7 * 40, 3, 5, 168).unwrap(),
        7 * 40 + 3 * 224 + 5 * 40 + 168
    );
    assert_eq!(staging::sum([124, 48, 96]).unwrap(), 268);
}

#[test]
fn record_and_joint_staging_overflows_are_structured_rejections() {
    let error = staging::sum([u64::MAX, 1]).unwrap_err();
    assert!(matches!(
        error,
        CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "场景上传暂存算术",
            required_bytes: u64::MAX,
            max_bytes: _,
        }
    ));
    if let Ok(count) = usize::try_from(u64::MAX / 112 + 1) {
        assert!(staging::instance_bytes(0, count, 0, 0).is_err());
    }
    assert!(staging::instance_bytes(176, 0, 0, u64::MAX - 175).is_err());
}
