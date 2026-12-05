//! 冷布局只消费真实解析bindings；不按作者ordinal或batch末值猜实例参数。
use super::super::super::mesh::SceneMesh;
use crate::canvas_wgpu::CanvasRenderError;
use std::{collections::HashMap, sync::Arc};
use xor_xsl::MaterialParameterBindings;

pub(in crate::canvas_wgpu::scene) type BindingKey = ([u8; 32], Vec<[u32; 4]>);
pub(in crate::canvas_wgpu::scene) fn key(binding: &MaterialParameterBindings) -> BindingKey {
    (binding.layout_digest(), binding.cells().to_vec())
}

fn invalid() -> CanvasRenderError {
    CanvasRenderError::InvalidSceneMaterial {
        reason: "命名参数银行布局或同版材质槽无效",
    }
}

pub(in crate::canvas_wgpu::scene) fn prepare_mesh(
    mesh: &mut SceneMesh,
    storage: bool,
    uniform_alignment: u32,
    cpu_limit: u64,
) -> Result<(), CanvasRenderError> {
    if mesh.material_named_bindings.len() != mesh.material_parameters.len() {
        return Err(invalid());
    }
    let alignment = u64::from(uniform_alignment);
    if alignment == 0 || !alignment.is_power_of_two() {
        return Err(invalid());
    }
    let uniform_stride = 512u64.checked_add(alignment - 1).ok_or_else(invalid)? & !(alignment - 1);
    let seed = if storage { 16 } else { uniform_stride };
    let upper = mesh
        .material_named_bindings
        .iter()
        .filter(|b| !b.cells().is_empty())
        .try_fold(seed, |bytes, b| {
            bytes
                .checked_add(if storage {
                    b.cells().len() as u64 * 16
                } else {
                    uniform_stride
                })
                .ok_or_else(invalid)
        })?;
    if upper > cpu_limit {
        return Err(CanvasRenderError::SceneBufferCapacityExceeded {
            resource: "命名参数冷布局CPU上界",
            required_bytes: upper,
            max_bytes: cpu_limit,
        });
    }
    let mut cells = Vec::new();
    cells
        .try_reserve_exact((upper / 16) as usize)
        .map_err(|_| invalid())?;
    // 零接口共享一个真实合法binding seed；不把未绑定读操作变成越界访问。
    cells.resize(
        if storage {
            1
        } else {
            uniform_stride as usize / 16
        },
        [0; 4],
    );
    let mut descriptors = HashMap::<BindingKey, [u32; 4]>::new();
    for (parameters, binding) in mesh
        .material_parameters
        .iter_mut()
        .zip(&mesh.material_named_bindings)
    {
        if binding.cells().is_empty() {
            parameters.named_parameters = [0; 4];
            continue;
        }
        if binding.cells().len() > 32 {
            return Err(invalid());
        }
        let identity = key(binding);
        let descriptor = *descriptors.entry(identity).or_insert_with(|| {
            let base = cells.len();
            cells.extend_from_slice(binding.cells());
            if !storage {
                cells.resize(base + uniform_stride as usize / 16, [0; 4]);
            }
            let digest = binding.layout_digest();
            [
                base as u32,
                binding.cells().len() as u32,
                u32::from_le_bytes(digest[0..4].try_into().unwrap()),
                u32::from_le_bytes(digest[4..8].try_into().unwrap()),
            ]
        });
        if cells.len() > u32::MAX as usize {
            return Err(invalid());
        }
        parameters.named_parameters = descriptor;
    }
    for batch in &mut mesh.batches {
        let descriptor = if batch.material.named_parameters.cells().is_empty() {
            [0; 4]
        } else {
            *descriptors
                .get(&key(&batch.material.named_parameters))
                .ok_or_else(invalid)?
        };
        batch.material_key = batch.material_key.clone().with_named_parameters(descriptor);
    }
    mesh.named_parameter_cells = Arc::from(cells);
    Ok(())
}
