//! 暂存量已由各实际页Copy分别保留padding，跨域只做checked合计。
use super::staging::checked_staging_sum;
use super::{CanvasRenderError, FRAME_UNIFORM_RESERVE};

#[test]
fn scene_staging_preserves_page_copy_padding_without_frame_reserve() {
    let two_page_writes = [144 + 8, 24 + 8, 192 + 8, 36 + 8];
    let geometry = checked_staging_sum(two_page_writes).unwrap();
    assert_eq!(geometry, 428);
    assert_eq!(checked_staging_sum([112, geometry, 0]).unwrap(), 540);
    assert_eq!(checked_staging_sum([0; 3]).unwrap(), 0);
    assert_eq!(
        checked_staging_sum([FRAME_UNIFORM_RESERVE, 540]).unwrap(),
        FRAME_UNIFORM_RESERVE + 540
    );
}

#[test]
fn combined_scene_admission_rejects_overflow_without_mutation() {
    assert_eq!(checked_staging_sum([u64::MAX - 8, 8]).unwrap(), u64::MAX);
    assert!(matches!(
        checked_staging_sum([u64::MAX - 8, 9]),
        Err(CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "场景上传暂存算术",
            ..
        })
    ));
    assert!(checked_staging_sum([FRAME_UNIFORM_RESERVE, u64::MAX]).is_err());
    assert_eq!(checked_staging_sum([16, 32 + 8, 16 + 8]).unwrap(), 80);
}
