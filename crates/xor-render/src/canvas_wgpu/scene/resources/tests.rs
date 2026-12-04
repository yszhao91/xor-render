use super::buffers::plan_buffer_upload;
use crate::canvas_wgpu::CanvasRenderError;

#[test]
fn upload_plan_uses_power_of_two_growth_within_device_limit() {
    let plan = plan_buffer_upload("测试缓冲区", 300, 128, 1024).unwrap();
    assert_eq!(plan.required, 300);
    assert_eq!(plan.new_capacity, Some(512));
}

#[test]
fn upload_plan_caps_growth_at_device_limit() {
    let plan = plan_buffer_upload("测试缓冲区", 900, 512, 1000).unwrap();
    assert_eq!(plan.new_capacity, Some(1000));
}

#[test]
fn upload_plan_reuses_sufficient_capacity() {
    let plan = plan_buffer_upload("测试缓冲区", 300, 512, 1024).unwrap();
    assert_eq!(plan.new_capacity, None);
}

#[test]
fn upload_plan_rejects_request_above_device_limit() {
    let error = plan_buffer_upload("顶点缓冲区", 1025, 512, 1024).unwrap_err();
    assert_eq!(
        error,
        CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "顶点缓冲区",
            required_bytes: 1025,
            max_bytes: 1024,
        }
    );
}
