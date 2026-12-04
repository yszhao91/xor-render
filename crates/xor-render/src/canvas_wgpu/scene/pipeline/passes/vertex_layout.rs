//! 顶点与实例布局仍沿原Storage/Attributes合同，不增加ABI。
use super::super::super::instance_binding::storage_instances;
use super::super::super::mesh::{SceneInstance, SceneVertex};

fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<SceneVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &SceneVertex::ATTRIBUTES,
    }
}

fn instance_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<SceneInstance>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &SceneInstance::ATTRIBUTES,
    }
}

pub(in crate::canvas_wgpu::scene) fn vertex_buffers(
    device: &wgpu::Device,
) -> Vec<wgpu::VertexBufferLayout<'static>> {
    if storage_instances(device) {
        vec![vertex_layout()]
    } else {
        vec![vertex_layout(), instance_layout()]
    }
}
