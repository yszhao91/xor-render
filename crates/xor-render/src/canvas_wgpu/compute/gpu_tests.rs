//! 必须经可信Cook、真实Host、生产图和共同提交；不创建等效裸Compute替代被测通道。
mod async_loss;
mod budgets;
mod fixture;
mod images;
mod lifecycle;
mod matrix;
#[test]
#[ignore = "真实Host D3采样/StorageImage与行pitch；Root双API执行"]
fn compute_host_true_volume_storage_image() {
    images::volume();
}
#[test]
#[ignore = "真实Host linear/Float32 nearest与禁止静默过滤；Root双API执行"]
fn compute_host_sampler_filterability_and_image_readback() {
    images::sampling();
}
mod native_ir;
#[test]
#[ignore = "真实Native DX12/Vulkan；匿名var/数组/modf/frexp完整数值"]
fn compute_host_native_ir_anonymous_mutation() {
    native_ir::run();
}
mod requests;
#[test]
#[ignore = "真实共享GPU与examples项目；Root统一执行DX12/Vulkan"]
fn cooked_python_and_native_compute_host_matrix() {
    matrix::run();
}
#[test]
#[ignore = "真实GPU；取消、旧帧、COW与Renderer域"]
fn compute_host_scope_cancellation_and_old_frames() {
    lifecycle::run();
}
#[test]
#[ignore = "真实GPU；原账本精确/少一字节与零创建拒绝"]
fn compute_host_exact_budgets_and_atomic_refusal() {
    budgets::run();
}
#[test]
#[ignore = "真实GPU独立Device；必须最后销毁实际设备"]
fn compute_host_device_loss_is_not_zero_success() {
    lifecycle::device_loss();
}

mod fullscreen;
#[test]
#[ignore = "真实Graphics Host共享附件/两pass后处理/完整half oracle；Root统一双API执行"]
fn graphics_host_fullscreen_sequence_and_postprocess() {
    fullscreen::run();
}

mod logical_layouts;
#[test]
#[ignore = "真实规范化Native IR：共享bool/barrier/属性同IR及嵌套padding；Root双API执行"]
fn compute_host_logical_layouts_bool_and_nested_padding() {
    logical_layouts::run();
}

mod graphics;
#[test]
#[ignore = "真实Cook/Graphics Host的VB/IB/Depth与整图独立oracle；Root双API"]
fn graphics_host_vertex_index_depth_and_multiple_draws() {
    graphics::run();
}
