//! 固定Uniform费用与真实观察owner配票据；裸clone不可绕过最后owner收费。
use super::*;
use crate::canvas_wgpu::resource_budget::ResourceLease;

pub(in crate::canvas_wgpu::scene::gpu_tests) fn uniform_capacity(device: &wgpu::Device) -> u64 {
    crate::canvas_wgpu::scene::view_uniforms::ViewUniformLayout::plan(&device.limits())
        .unwrap()
        .bytes()
        + crate::canvas_wgpu::scene::post::PostProcessor::uniform_capacity(&device.limits())
            .unwrap()
}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn uniform_bytes(
    renderer: &WgpuCanvasRenderer,
) -> u64 {
    renderer.scene.view_uniforms.capacity_bytes() + renderer.scene.post.uniform_capacity_bytes()
}

#[derive(Debug)]
pub(in crate::canvas_wgpu::scene::gpu_tests) struct TargetHandles {
    textures: Vec<wgpu::Texture>,
    _leases: Vec<ResourceLease>,
}
impl std::ops::Deref for TargetHandles {
    type Target = [wgpu::Texture];
    fn deref(&self) -> &Self::Target {
        &self.textures
    }
}
impl PartialEq for TargetHandles {
    fn eq(&self, other: &Self) -> bool {
        self.textures == other.textures
    }
}
impl Eq for TargetHandles {}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn target_handles(
    renderer: &WgpuCanvasRenderer,
) -> TargetHandles {
    let targets = renderer.scene.targets.as_ref().unwrap();
    let shadow = renderer.scene.shadow_families.family_for_view(0);
    let textures = [
        &targets.hdr,
        &targets.depth,
        &targets.bloom_a,
        &targets.bloom_b,
        shadow.view,
    ]
    .into_iter()
    .map(|view| view.texture().clone())
    .collect();
    let mut leases = targets.resource_leases().to_vec();
    leases.push(shadow.lease.clone());
    TargetHandles {
        textures,
        _leases: leases,
    }
}

#[derive(Debug)]
pub(in crate::canvas_wgpu::scene::gpu_tests) struct TargetBindings {
    groups: Vec<wgpu::BindGroup>,
    _leases: Vec<ResourceLease>,
}
impl PartialEq for TargetBindings {
    fn eq(&self, other: &Self) -> bool {
        self.groups == other.groups
    }
}
impl Eq for TargetBindings {}
pub(in crate::canvas_wgpu::scene::gpu_tests) fn target_bindings(
    renderer: &WgpuCanvasRenderer,
) -> TargetBindings {
    let bindings = renderer.scene.target_bindings.as_ref().unwrap();
    let mut groups = bindings.post.test_bind_groups();
    let (lighting, lighting_leases) = renderer.scene.test_lighting_binding_resources();
    groups.push(lighting);
    let mut leases = renderer
        .scene
        .targets
        .as_ref()
        .unwrap()
        .resource_leases()
        .to_vec();
    leases.extend(lighting_leases);
    leases.push(renderer.scene.post.test_uniform_owner().1);
    TargetBindings {
        groups,
        _leases: leases,
    }
}

pub(in crate::canvas_wgpu::scene::gpu_tests) fn distinct_texture_count(
    textures: &[wgpu::Texture],
) -> usize {
    textures
        .iter()
        .enumerate()
        .filter(|(index, texture)| !textures[..*index].contains(texture))
        .count()
}
