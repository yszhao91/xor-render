//! 只以逐页实际descriptor检查VB/IB；聚合几何字节不代表一个Buffer。
use super::{OcclusionProducerError, error::checked_buffer, planning::SeedInputCapacities};
use crate::canvas_wgpu::scene::{mesh::SceneMesh, resources::geometry_pages::GeometryPageCapacity};

pub(super) fn validate(
    capacities: SeedInputCapacities,
    pages: &[GeometryPageCapacity],
    limits: &wgpu::Limits,
    mesh: &SceneMesh,
    validate_pages: bool,
) -> Result<(), OcclusionProducerError> {
    for (label, bytes, minimum) in [
        ("实际对象变换", capacities.transforms, 112),
        ("实际对象外观", capacities.appearances, 16),
        ("实际绘制引用", capacities.references, 16),
        (
            "实际对象身份",
            capacities.metadata,
            super::super::gpu_scene::TABLE_STRIDES[3],
        ),
        (
            "实际材质参数",
            capacities.materials,
            crate::canvas_wgpu::scene::materials::MaterialParameters::BYTE_SIZE,
        ),
    ] {
        checked_buffer(limits, label, bytes, true)?;
        if bytes < minimum {
            return Err(OcclusionProducerError::InvalidInput(
                "seed实际Storage绑定小于ABI行",
            ));
        }
    }
    // 空目录仍有一对4B初始化页；它不是用户逻辑几何或可绘制三角。
    if pages.len() != mesh.page_extents.len().max(1) {
        return Err(OcclusionProducerError::InvalidInput(
            "seed页容量目录与未来mesh不同版",
        ));
    }
    // 权威mesh revision已相同且catalog仍拥有冷计划；稳定帧不扫描完整页目录。
    for (slot, page) in pages
        .iter()
        .enumerate()
        .take(if validate_pages { pages.len() } else { 0 })
    {
        checked_buffer(limits, "实际Scene页顶点", page.vertices, false)?;
        checked_buffer(limits, "实际Scene页索引", page.indices, false)?;
        let required = mesh.page_extents.get(slot).map_or([4, 4], |extent| {
            [
                u64::from(extent.vertices)
                    * std::mem::size_of::<super::super::mesh::SceneVertex>() as u64,
                u64::from(extent.indices) * 4,
            ]
        });
        if page.vertices < required[0].max(4) || page.indices < required[1].max(4) {
            return Err(OcclusionProducerError::InvalidInput(
                "seed实际页容量未覆盖未来mesh",
            ));
        }
    }
    if (mesh.instances.len() as u64)
        .checked_mul(16)
        .ok_or(OcclusionProducerError::CapacityOverflow)?
        > capacities.references
    {
        return Err(OcclusionProducerError::InvalidInput(
            "seed引用表未覆盖当前mesh",
        ));
    }
    Ok(())
}
