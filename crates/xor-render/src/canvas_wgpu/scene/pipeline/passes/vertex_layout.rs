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

/// 不量化、不改变分量顺序的连续位置（m）。相机预写和投影共用同一位置 ABI。
pub(in crate::canvas_wgpu::scene) fn position_layout() -> wgpu::VertexBufferLayout<'static> {
    wgpu::VertexBufferLayout {
        array_stride: size_of::<[f32; 3]>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &[wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: 0,
            shader_location: 0,
        }],
    }
}
