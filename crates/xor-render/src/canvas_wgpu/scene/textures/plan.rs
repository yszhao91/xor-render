//! 仅计算实际格式的块行与暂存合同；不创建GPU对象或padding图像。
mod layout;
mod staging;
pub(in crate::canvas_wgpu::scene) use layout::MipUploadPlan;
