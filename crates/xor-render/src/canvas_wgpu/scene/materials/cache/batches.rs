//! 联合准入后消费全部实际owner，NoRender仍真实计费而不提前创建可选PSO。
use super::super::{
    bindings::{create_binding_with_normal, GpuMaterial},
    coating::create_coated_binding,
    specular::create_specular_binding,
    MaterialBatchPreparation, MaterialBindingPlan, MaterialGpuCache, MaterialParameters,
    ParameterOwner,
};
use crate::canvas_wgpu::{resource_budget::ResourceLease, scene::mesh::SceneBatch};
impl MaterialGpuCache {
    #[expect(
        clippy::too_many_arguments,
        reason = "联合准入分别借用原材质、清漆和高光布局及同次参数凭证，保持独立资源所有权"
    )]
    pub(in crate::canvas_wgpu::scene) fn prepare_batches(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        coated_layout: Option<&wgpu::BindGroupLayout>,
        specular_layouts: [Option<&wgpu::BindGroupLayout>; 2],
        batches: &[SceneBatch],
        parameters: Option<(&wgpu::Buffer, &ResourceLease)>,
        mut plan: MaterialBindingPlan,
    ) -> MaterialBatchPreparation {
        assert_eq!(
            plan.storage(),
            parameters.is_some(),
            "获准材质计划必须消费同一实例布局"
        );
        let named = self
            .named
            .as_ref()
            .expect("命名参数银行必须在整帧准入后提交")
            .clone();
        let same_parameters = match (&self.parameters, parameters) {
            (None, None) => true,
            (Some(owner), Some((buffer, lease))) => {
                owner.buffer == *buffer && owner.lease.same_allocation(lease)
            }
            _ => false,
        };
        if !same_parameters || plan.force_rebuild() {
            self.materials.clear();
            self.parameters = parameters.map(|(buffer, lease)| ParameterOwner {
                buffer: buffer.clone(),
                lease: lease.clone(),
            });
        }
        let live = batches
            .iter()
            .map(|batch| &batch.material_key)
            .collect::<std::collections::HashSet<_>>();
        self.materials.retain(|key, _| live.contains(key));
        let mut uploaded = 0;
        let mut sampling_uploaded = 0;
        let mut created = 0;
        for batch in batches {
            let control = batch
                .material_key
                .control_key()
                .and_then(|key| plan.control_owners.get(key))
                .cloned();
            let normal = batch
                .material_key
                .normal_key()
                .and_then(|key| plan.normal_owners.get(key))
                .cloned()
                .or_else(|| {
                    self.materials
                        .get(&batch.material_key)
                        .and_then(|m| m.normal.clone())
                });
            if self
                .materials
                .get(&batch.material_key)
                .is_some_and(|material| {
                    std::sync::Arc::ptr_eq(&material.named, &named)
                        && material.control.as_ref().map(|o| &o.key)
                            == control.as_ref().map(|o| &o.key)
                        && material.sampling.key == plan.sampling_key(&batch.material_key)
                        && match (&normal, &material.normal) {
                            (Some(a), Some(b)) => std::sync::Arc::ptr_eq(a, b),
                            (None, None) => true,
                            _ => false,
                        }
                        && material.coating.as_ref().map(|c| c.key)
                            == plan.coating.key(&batch.material_key)
                        && material.specular.as_ref().map(|s| s.key)
                            == plan.specular.key(&batch.material_key)
                        && material.glass.as_ref().map(|s| s.key)
                            == plan.glass.key(&batch.material_key)
                        && material.layers.as_ref().map(|s| s.key)
                            == plan.layers.key(&batch.material_key)
                })
            {
                continue;
            }
            let (sampling, sampling_bytes) = plan.take_sampling(&batch.material_key, device);
            sampling_uploaded += sampling_bytes;
            self.sampling
                .insert(sampling.key, std::sync::Arc::downgrade(&sampling));
            let (coating, coat_bytes) = plan.coating.take(&batch.material_key, device);
            sampling_uploaded += coat_bytes;
            if let Some(owner) = &coating {
                self.coating
                    .insert(owner.key, std::sync::Arc::downgrade(owner));
            }
            let (specular, spec_bytes) = plan.specular.take(&batch.material_key, device);
            sampling_uploaded += spec_bytes;
            if let Some(owner) = &specular {
                self.specular
                    .insert(owner.key, std::sync::Arc::downgrade(owner));
            }
            let (glass, glass_bytes) = plan.glass.take(&batch.material_key, device);
            sampling_uploaded += glass_bytes;
            if let Some(owner) = &glass {
                self.glass
                    .insert(owner.key, std::sync::Arc::downgrade(owner));
            }
            let (layers, layer_bytes) = plan.layers.take(&batch.material_key, device);
            sampling_uploaded += layer_bytes;
            if let Some(owner) = &layers {
                self.layers
                    .insert(owner.key, std::sync::Arc::downgrade(owner));
            }
            let mut uniform = MaterialParameters::from(&batch.material);
            uniform.named_parameters = batch.material_key.named_descriptor();
            uniform.optics[2] = f32::from(batch.material_key.program_digest().is_some());
            batch.material_key.apply_lightmap(&mut uniform);
            let reuse_uniform = parameters.is_none() && !plan.has_uniform(&batch.material_key);
            let parameter_lease = parameters.map_or_else(
                || {
                    if plan.has_uniform(&batch.material_key) {
                        plan.take_uniform(&batch.material_key)
                    } else {
                        self.materials[&batch.material_key].parameter_lease.clone()
                    }
                },
                |(_, lease)| lease.clone(),
            );
            let buffer = parameters.is_none().then(|| {
                if let Some(old) = self
                    .materials
                    .get(&batch.material_key)
                    .filter(|_| reuse_uniform)
                    .and_then(|m| m._uniform.as_ref())
                {
                    if old.size() == parameter_lease.bytes() {
                        return old.clone();
                    }
                }
                uploaded += crate::canvas_wgpu::scene::materials::MaterialParameters::BYTE_SIZE;
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Xor 生产材质 Uniform"),
                    size: std::mem::size_of::<MaterialParameters>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM,
                    mapped_at_creation: true,
                });
                buffer
                    .slice(..)
                    .get_mapped_range_mut()
                    .copy_from_slice(bytemuck::bytes_of(&uniform));
                buffer.unmap();
                buffer
            });
            let parameter_buffer = parameters.map_or_else(
                || buffer.as_ref().expect("属性入口使用 Uniform"),
                |(buffer, _)| buffer,
            );
            self.textures
                .prepare_samplers(device, batch.material.textures.samplers.resolved());
            assert_eq!(
                parameter_buffer.size(),
                parameter_lease.bytes(),
                "材质绑定必须消费实际容量凭证"
            );
            let (bind_group, texture_leases) = create_binding_with_normal(
                device,
                layout,
                (
                    parameter_buffer,
                    &sampling,
                    &named,
                    uniform.named_parameters,
                ),
                &self.textures,
                &batch.material.textures,
                parameters.is_some(),
                &format!("Xor 材质 {}", batch.material.key),
                normal.as_deref(),
            );
            let (coated_bind_group, texture_leases) =
                if let (Some(coating), Some(coated_layout)) = (&coating, coated_layout) {
                    let textures = batch.material_key.textures();
                    self.textures.prepare_samplers(
                        device,
                        textures.clearcoat.as_ref().unwrap().samplers.resolved(),
                    );
                    let (group, leases) = create_coated_binding(
                        device,
                        coated_layout,
                        (
                            parameter_buffer,
                            &sampling,
                            &named,
                            uniform.named_parameters,
                        ),
                        coating,
                        &self.textures,
                        &textures,
                        parameters.is_some(),
                    );
                    (Some(group), leases)
                } else {
                    (None, texture_leases)
                };
            let (specular_bind_group, texture_leases) =
                if let (Some(specular), Some(specular_layout)) = (
                    &specular,
                    specular_layouts[usize::from(batch.material_key.coated())],
                ) {
                    let textures = batch.material_key.textures();
                    if let Some(coat) = &textures.clearcoat {
                        self.textures
                            .prepare_samplers(device, coat.samplers.resolved());
                    }
                    self.textures.prepare_samplers(
                        device,
                        textures.specular.as_ref().unwrap().samplers.resolved(),
                    );
                    let (group, leases) = create_specular_binding(
                        device,
                        specular_layout,
                        (
                            parameter_buffer,
                            &sampling,
                            &named,
                            uniform.named_parameters,
                        ),
                        coating.as_deref(),
                        specular,
                        &self.textures,
                        &textures,
                        parameters.is_some(),
                    );
                    (Some(group), leases)
                } else {
                    (None, texture_leases)
                };
            created += u32::from(specular_bind_group.is_some());
            created += 1 + u32::from(coated_bind_group.is_some());
            self.materials.insert(
                batch.material_key.clone(),
                GpuMaterial {
                    named_descriptor: uniform.named_parameters,
                    named: named.clone(),
                    control,
                    control_bind_group: None,
                    normal,
                    _uniform: buffer,
                    bind_group,
                    texture_leases,
                    parameter_lease,
                    sampling,
                    coating,
                    coated_bind_group,
                    specular,
                    specular_bind_group,
                    glass,
                    glass_bind_group: None,
                    layers,
                    layers_bind_group: None,
                    layers_opaque_bind_group: None,
                    lightmap_bind_group: None,
                    lightmap_opaque_bind_group: None,
                },
            );
        }
        self.finish_batch_plan(plan);
        MaterialBatchPreparation {
            parameter_upload_bytes: uploaded,
            sampling_upload_bytes: sampling_uploaded,
            bindings_created: created,
        }
    }
}
