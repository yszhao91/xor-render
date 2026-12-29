//! 在业务提交与GPU创建之前验证真实尺寸、角色、视图资格及allocation一致性。
use super::*;
use crate::production::frame_graph::{ProductionGraphError, ProductionPass};

fn invalid(reason: &str) -> ProductionGraphError {
    ProductionGraphError::InvalidGraph(format!("辅助附件：{reason}"))
}

pub(super) fn validate(
    views: &[AuxiliaryGraphView],
    ids: Option<AuxiliaryGraphBuffer>,
) -> Result<Vec<AuxiliaryGraphAccess>, ProductionGraphError> {
    if views.is_empty() {
        return if ids.is_none() {
            Ok(Vec::new())
        } else {
            Err(invalid("无有效视图不能导入token目录"))
        };
    }
    if views.len() > 16 {
        return Err(invalid("有效视图数不能超过16"));
    }
    // 全图一次决定两种时域输出能否直通。同一宿主中部分视图可以不请求 TAA。
    let direct = views.iter().any(|v| {
        v.source_predicted_previous_depth.is_some()
            && v.source_predicted_previous_depth == v.predicted_previous_depth
    });
    let mut accesses = Vec::new();
    let mut slots = std::collections::HashSet::new();
    let mut identities = std::collections::HashSet::new();
    for (index, view) in views.iter().enumerate() {
        if direct
            && (view.source_sample_count != 1
                || view.source_motion_vectors != view.motion_vectors
                || view.source_predicted_previous_depth != view.predicted_previous_depth)
        {
            return Err(invalid("时域直通要求单采样和同一组真实运动及预测深度"));
        }
        if view.requested.is_empty()
            || view.output_slot >= 16
            || view.view_id.is_empty()
            || !slots.insert(view.output_slot)
            || !identities.insert(&view.view_id)
        {
            return Err(invalid("有效附件视图必须非空、身份及槽位唯一"));
        }
        if view.extent.contains(&0)
            || !matches!(view.source_sample_count, 1 | 4)
            || view.rect.clipped(view.extent[0], view.extent[1]) != Some(view.rect)
            || views[..index].iter().any(|other| {
                other.extent != view.extent
                    || other.source_sample_count != view.source_sample_count
                    || overlaps(other.rect, view.rect)
            })
        {
            return Err(invalid("宿主尺寸、采样数或非重叠有效区域不一致"));
        }
        append(
            &mut accesses,
            view,
            AuxiliaryGraphRole::SourceDepth,
            Some(view.source_depth),
            true,
            AuxiliaryGraphFormat::Depth32Float,
            direct,
        )?;
        append(
            &mut accesses,
            view,
            AuxiliaryGraphRole::SourceNormalRoughness,
            view.source_normal_roughness,
            view.requested.normal_roughness,
            AuxiliaryGraphFormat::Rgba16Float,
            direct,
        )?;
        append(
            &mut accesses,
            view,
            AuxiliaryGraphRole::SourceObjectId,
            view.source_object_id,
            view.requested.object_id,
            if direct && view.source_object_id == view.object_id {
                AuxiliaryGraphFormat::R32Uint
            } else {
                AuxiliaryGraphFormat::Rg16Uint
            },
            direct,
        )?;
        append(
            &mut accesses,
            view,
            AuxiliaryGraphRole::SourceMotionVectors,
            view.source_motion_vectors,
            view.requested.motion_vectors,
            AuxiliaryGraphFormat::Rgba16Float,
            direct,
        )?;
        let taa = view.source_predicted_previous_depth.is_some();
        if taa != view.predicted_previous_depth.is_some()
            || (taa
                && !(view.requested.depth
                    && view.requested.object_id
                    && view.requested.motion_vectors))
        {
            return Err(invalid(
                "预测旧深度必须与TAA必要depth/ID/motion同版完整出现",
            ));
        }
        append(
            &mut accesses,
            view,
            AuxiliaryGraphRole::SourcePredictedPreviousDepth,
            view.source_predicted_previous_depth,
            taa,
            AuxiliaryGraphFormat::R32Float,
            direct,
        )?;
        append(
            &mut accesses,
            view,
            AuxiliaryGraphRole::PredictedPreviousDepth,
            view.predicted_previous_depth,
            taa,
            AuxiliaryGraphFormat::R32Float,
            direct,
        )?;
        append(
            &mut accesses,
            view,
            AuxiliaryGraphRole::Depth,
            view.depth,
            view.requested.depth,
            AuxiliaryGraphFormat::R32Float,
            direct,
        )?;
        append(
            &mut accesses,
            view,
            AuxiliaryGraphRole::NormalRoughness,
            view.normal_roughness,
            view.requested.normal_roughness,
            AuxiliaryGraphFormat::Rgba16Float,
            direct,
        )?;
        append(
            &mut accesses,
            view,
            AuxiliaryGraphRole::ObjectId,
            view.object_id,
            view.requested.object_id,
            AuxiliaryGraphFormat::R32Uint,
            direct,
        )?;
        append(
            &mut accesses,
            view,
            AuxiliaryGraphRole::MotionVectors,
            view.motion_vectors,
            view.requested.motion_vectors,
            AuxiliaryGraphFormat::Rgba16Float,
            direct,
        )?;
    }
    if let Some(ids) = ids {
        if ids.allocation_id == 0
            || ids.logical_bytes == 0
            || ids.logical_bytes % 4 != 0
            || accesses
                .iter()
                .any(|a| a.texture.allocation_id == ids.allocation_id)
        {
            return Err(invalid("token目录必须为非零、完整4B元素且独立的实际分配"));
        }
    }
    if views.iter().any(|v| v.requested.object_id) != ids.is_some() {
        return Err(invalid("对象ID输出与实际源token目录资格不一致"));
    }
    Ok(accesses)
}

fn append(
    accesses: &mut Vec<AuxiliaryGraphAccess>,
    view: &AuxiliaryGraphView,
    role: AuxiliaryGraphRole,
    texture: Option<AuxiliaryGraphTexture>,
    required: bool,
    format: AuxiliaryGraphFormat,
    direct: bool,
) -> Result<(), ProductionGraphError> {
    if required != texture.is_some() {
        return Err(invalid("未请求输出或必要源附件资格不一致"));
    }
    let Some(texture) = texture else {
        return Ok(());
    };
    let source = matches!(
        role,
        AuxiliaryGraphRole::SourceDepth
            | AuxiliaryGraphRole::SourceNormalRoughness
            | AuxiliaryGraphRole::SourceObjectId
            | AuxiliaryGraphRole::SourceMotionVectors
            | AuxiliaryGraphRole::SourcePredictedPreviousDepth
    );
    let sample_count = if source { view.source_sample_count } else { 1 };
    let bytes = u64::from(view.extent[0])
        .checked_mul(u64::from(view.extent[1]))
        .and_then(|n| n.checked_mul(format.bytes_per_pixel()))
        .and_then(|n| n.checked_mul(u64::from(sample_count)));
    if texture.allocation_id == 0
        || texture.format != format
        || bytes != Some(texture.logical_bytes)
    {
        return Err(invalid("附件格式、采样尺寸或实际逻辑字节数不一致"));
    }
    // 同一物理纹理只能有一个写入者。以导出角色供时域消费者查找，不制造自读写。
    use AuxiliaryGraphRole as R;
    // 直写拾取编号仍要为解析程序提供远平面覆盖，两个角色必须指向同一物理纹理。
    let id = direct
        && view.source_object_id == view.object_id
        && matches!(role, R::SourceObjectId | R::ObjectId);
    let direct = id
        || direct
            && matches!(
                role,
                R::SourceMotionVectors
                    | R::MotionVectors
                    | R::SourcePredictedPreviousDepth
                    | R::PredictedPreviousDepth
            );
    let role = match role {
        R::SourceObjectId if id => R::ObjectId,
        R::SourceMotionVectors if direct => R::MotionVectors,
        R::SourcePredictedPreviousDepth if direct => R::PredictedPreviousDepth,
        _ => role,
    };
    let access = AuxiliaryGraphAccess {
        texture,
        role,
        extent: view.extent,
        sample_count,
        writer: if source || direct {
            ProductionPass::ScreenSurface
        } else {
            ProductionPass::ScreenSurfaceResolve
        },
        clear: if matches!(
            role,
            AuxiliaryGraphRole::SourceDepth | AuxiliaryGraphRole::Depth
        ) {
            AuxiliaryGraphClear::DepthZero
        } else {
            AuxiliaryGraphClear::Zero
        },
        store: true,
        sampled_by: (id || source && !direct).then_some(ProductionPass::ScreenSurfaceResolve),
    };
    if accesses
        .iter()
        .any(|a| a.role == role && a.texture != texture)
    {
        return Err(invalid("同宿主相同角色必须引用同一实际atlas"));
    }
    if let Some(previous) = accesses
        .iter()
        .find(|a| a.texture.allocation_id == texture.allocation_id)
    {
        if *previous != access {
            return Err(invalid("同一allocation不能承载不同角色或描述"));
        }
    } else {
        accesses.push(access);
    }
    Ok(())
}

fn overlaps(a: PhysicalCanvasRect, b: PhysicalCanvasRect) -> bool {
    u64::from(a.x) < u64::from(b.x) + u64::from(b.width)
        && u64::from(b.x) < u64::from(a.x) + u64::from(a.width)
        && u64::from(a.y) < u64::from(b.y) + u64::from(b.height)
        && u64::from(b.y) < u64::from(a.y) + u64::from(a.height)
}
