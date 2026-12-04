//! Core声明与真实设备资源共同形成唯一BGL，语言摘要不冒充Pipeline布局身份。
mod signature;
mod stage;
use super::{images, types::*, ComputeError as E};
pub(super) use stage::bindings as reflect_stage;
use xor_xsl::shader_module::{
    ShaderBufferAddressSpace as Space, ShaderModuleReflection, ShaderModuleResourceKind as Kind,
    ShaderModuleStage,
};
#[derive(Clone)]
pub(in crate::canvas_wgpu) struct BindingLayout {
    pub group: u32,
    pub binding: u32,
    pub kind: Kind,
    pub ty: Option<wgpu::BindingType>,
    pub visibility: wgpu::ShaderStages,
}
impl BindingLayout {
    pub fn buffer(&self) -> Option<(Space, u64, Option<u32>)> {
        match self.kind {
            Kind::Buffer {
                address_space,
                layout,
            } => Some((
                address_space,
                layout.minimum_size?,
                layout.runtime_array_stride,
            )),
            _ => None,
        }
    }
}
pub(in crate::canvas_wgpu) type SamplingPairs = Vec<([u32; 2], [u32; 2])>;
pub(super) fn reflect(
    reflection: &ShaderModuleReflection,
    limits: &wgpu::Limits,
) -> Result<(Vec<BindingLayout>, [u32; 3]), E> {
    let [entry] = reflection.entries.as_slice() else {
        return Err(E::Invalid("特化结果不是唯一entry".into()));
    };
    if entry.stage != ShaderModuleStage::Compute {
        return Err(E::Unsupported("本Host片仅执行Compute entry".into()));
    }
    if entry.workgroup_size_overridable.iter().any(|v| *v) {
        return Err(E::Invalid("工作组仍有未解尺寸".into()));
    }
    let shared = entry.workgroup_storage_bytes.ok_or_else(|| {
        E::Unsupported("共享存储WGSL布局无法证明（含未特化或Naga29 bool元数据缺口）".into())
    })?;
    let size = entry.workgroup_size;
    let max = [
        limits.max_compute_workgroup_size_x,
        limits.max_compute_workgroup_size_y,
        limits.max_compute_workgroup_size_z,
    ];
    if size.iter().zip(max).any(|(n, m)| *n == 0 || *n > m)
        || size
            .into_iter()
            .try_fold(1u32, |n, v| n.checked_mul(v))
            .is_none_or(|n| n > limits.max_compute_invocations_per_workgroup)
        || shared > u64::from(limits.max_compute_workgroup_storage_size)
    {
        return Err(E::Invalid(
            "真实工作组维数/调用数/共享字节超过设备限额".into(),
        ));
    }
    let result = stage::bindings(reflection, limits)?;
    Ok((result, size))
}
pub(super) fn pairs(reflection: &ShaderModuleReflection) -> SamplingPairs {
    reflection.entries[0]
        .sampling_pairs
        .iter()
        .map(|p| {
            let t = &reflection.resources[p.texture_resource_index];
            let s = &reflection.resources[p.sampler_resource_index];
            ([t.group, t.binding], [s.group, s.binding])
        })
        .collect()
}
pub(super) fn qualify(
    bindings: &mut [BindingLayout],
    pairs: &SamplingPairs,
    r: &ComputeDispatchRequest,
    shapes: &images::ImageShapes,
) -> Result<(), E> {
    qualify_bindings(bindings, pairs, &r.bindings, r.into(), shapes)
}
pub(super) fn qualify_bindings(
    bindings: &mut [BindingLayout],
    pairs: &SamplingPairs,
    actual: &[ComputeBinding],
    r: ShaderResourceInputs<'_>,
    shapes: &images::ImageShapes,
) -> Result<(), E> {
    if actual.len() != bindings.len() {
        return Err(E::Invalid("绑定数量与entry不同".into()));
    }
    for b in bindings.iter_mut() {
        let actual = actual
            .iter()
            .find(|a| a.group == b.group && a.binding == b.binding)
            .ok_or_else(|| E::Invalid("缺entry资源绑定".into()))?;
        if matches!(b.kind, Kind::Buffer { .. })
            && !matches!(actual.resource, ComputeBindingResource::Buffer { .. })
        {
            return Err(E::Invalid("Buffer声明不匹配实际资源类别".into()));
        }
        if !matches!(b.kind, Kind::Buffer { .. }) {
            b.ty = Some(images::binding_type(&b.kind, &actual.resource, shapes, r)?);
        }
    }
    images::validate_pairs(bindings, pairs)?;
    Ok(())
}
pub(super) fn recheck(
    bindings: &[BindingLayout],
    pairs: &SamplingPairs,
    r: &ComputeDispatchRequest,
    shapes: &images::ImageShapes,
) -> Result<(), E> {
    recheck_bindings(bindings, pairs, &r.bindings, r.into(), shapes)
}
pub(super) fn signature(bindings: &[BindingLayout]) -> Result<[u8; 32], E> {
    signature::hash(bindings)
}
pub(super) fn create(
    device: &wgpu::Device,
    bindings: &[BindingLayout],
) -> Vec<wgpu::BindGroupLayout> {
    (0..bindings.last().map_or(0, |b| b.group + 1))
        .map(|group| {
            let entries = bindings
                .iter()
                .filter(|b| b.group == group)
                .map(|b| wgpu::BindGroupLayoutEntry {
                    binding: b.binding,
                    visibility: b.visibility,
                    ty: b.ty.expect("完整资源资格已证明BGL"),
                    count: None,
                })
                .collect::<Vec<_>>();
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Xor author Compute bindings"),
                entries: &entries,
            })
        })
        .collect()
}

pub(super) fn recheck_bindings(
    bindings: &[BindingLayout],
    pairs: &SamplingPairs,
    actual: &[ComputeBinding],
    r: ShaderResourceInputs<'_>,
    shapes: &images::ImageShapes,
) -> Result<(), E> {
    let mut candidate = bindings.to_vec();
    qualify_bindings(&mut candidate, pairs, actual, r, shapes)?;
    if candidate.iter().zip(bindings).any(|(a, b)| a.ty != b.ty) {
        return Err(E::Invalid(
            "Prepared BGL不兼容本次资源class/view/filter/access".into(),
        ));
    }
    Ok(())
}
