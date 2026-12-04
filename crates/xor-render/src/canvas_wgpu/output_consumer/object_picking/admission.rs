//! 真实设备/路由限制及原材质Alpha资格；只在单击时解析，非逐帧扫描。
use crate::canvas_wgpu::WgpuCanvasRenderer;
use crate::production::{RenderAlphaMode, RenderAssetSnapshot};

pub(super) fn unsupported(
    context: &xor_gpu::GpuContext,
    renderer: &WgpuCanvasRenderer,
    samples: u32,
) -> Option<&'static str> {
    if renderer
        .gpu_context
        .as_ref()
        .is_none_or(|owned| !std::ptr::eq(owned.as_ref(), context))
    {
        return Some("renderer与拾取Device不同");
    }
    let limits = context.device().limits();
    if limits.max_color_attachments < 1 || limits.max_bindings_per_bind_group < 10 {
        return Some("Device不支持整数ID表面布局");
    }
    let capabilities = &renderer.diagnostics().capabilities;
    if capabilities.instance_data_access == "storage_buffer" {
        let required = 5 + u32::from(capabilities.gpu_visibility);
        if limits.max_storage_buffers_per_shader_stage < required {
            return Some("Device不支持ID源Storage绑定");
        }
    } else if limits.max_vertex_attributes < 15 || limits.max_vertex_buffers < 3 {
        return Some("Device不支持ID源顶点属性");
    }
    for format in [
        wgpu::TextureFormat::Depth32Float,
        wgpu::TextureFormat::Rg16Uint,
        wgpu::TextureFormat::R32Uint,
    ] {
        let features = context.format_features(format);
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING;
        let sample_count = if format == wgpu::TextureFormat::R32Uint {
            1
        } else {
            samples
        };
        if !features.allowed_usages.contains(usage)
            || !features.flags.sample_count_supported(sample_count)
            || format == wgpu::TextureFormat::R32Uint
                && !features
                    .allowed_usages
                    .contains(wgpu::TextureUsages::COPY_SRC)
        {
            return Some("Device不支持同采样整数ID/深度附件");
        }
    }
    None
}

pub(super) fn unsupported_object(renderer: &WgpuCanvasRenderer, id: &str) -> bool {
    let Some(index) = renderer.object_indices.get(id) else {
        return true;
    };
    let object = &renderer.scene_snapshot.objects[*index];
    if !object.renderable || !object.pick_path.is_empty() {
        return true;
    }
    let binding = &object.material;
    let mesh = object
        .mesh_asset
        .as_deref()
        .and_then(|key| renderer.asset_snapshot.mesh(key));
    if let Some(mesh) = mesh {
        mesh.submeshes.iter().any(|submesh| {
            let key = binding.selected_key(
                submesh.material_slot as usize,
                submesh.default_material.as_deref(),
            );
            key.and_then(|key| alpha(&renderer.asset_snapshot, key, 0))
                .unwrap_or(binding.inline_surface.alpha_mode)
                == RenderAlphaMode::Blend
        })
    } else {
        let key = binding.selected_key(0, None);
        key.and_then(|key| alpha(&renderer.asset_snapshot, key, 0))
            .unwrap_or(binding.inline_surface.alpha_mode)
            == RenderAlphaMode::Blend
    }
}

fn alpha(assets: &RenderAssetSnapshot, key: &str, depth: usize) -> Option<RenderAlphaMode> {
    // 借原继承来源，不构造另一整份材质库；非法循环由原冷准入拒绝。
    if depth > assets.material_instances.len() {
        return None;
    }
    if let Some(material) = assets.material(key) {
        return Some(material.surface.alpha_mode);
    }
    let instance = assets
        .material_instances
        .iter()
        .find(|instance| instance.key == key)?;
    instance
        .overrides
        .alpha_mode
        .or_else(|| alpha(assets, &instance.parent, depth + 1))
}
