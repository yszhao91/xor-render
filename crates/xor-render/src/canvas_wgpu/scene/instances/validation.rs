//! 实例数值验证和相邻脏区计算。
use super::*;
use crate::canvas_wgpu::CanvasRenderError;
use std::ops::Range;

/// 只合并相邻槽位，不因稀疏修改扩大上传范围。
pub(in crate::canvas_wgpu::scene) fn dirty_ranges(
    writes: &[(u32, SceneInstance)],
) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for (slot, _) in writes {
        let slot = *slot as usize;
        if let Some(last) = ranges.last_mut().filter(|range| range.end == slot) {
            last.end += 1;
        } else {
            ranges.push(slot..slot + 1);
        }
    }
    ranges
}

/// 上传前验证，失败时不改变场景缓冲和实例缓存。
pub(in crate::canvas_wgpu::scene) fn validate_scene(
    scene: &CanvasSceneSnapshot,
) -> Result<(), CanvasRenderError> {
    let mut seen = HashSet::with_capacity(scene.objects.len());
    for object in &scene.objects {
        let reason = if object.id.is_empty() || !seen.insert(object.id.as_str()) {
            Some("对象 ID 必须非空且唯一")
        } else {
            crate::canvas_scene::transform::validate_object_fields(object).err()
        };
        if let Some(reason) = reason {
            return Err(CanvasRenderError::InvalidSceneInstance {
                object_id: object.id.clone(),
                reason,
            });
        }
    }
    Ok(())
}

/// 法线逆矩阵的数值验证只处理本次生成的记录，稳定对象不重复求逆。
pub(in crate::canvas_wgpu::scene) fn validate_instance(
    instance: &SceneInstance,
    object_id: &str,
) -> Result<(), CanvasRenderError> {
    let finite = instance
        .model
        .iter()
        .flatten()
        .chain(instance.normal.iter().flatten())
        .chain(instance.tint.iter())
        .all(|v| v.is_finite());
    let flags = instance.shadow_flags();
    if flags & !7 != 0 || (flags & 4 != 0 && flags & 2 == 0) || instance.layer_data[3] != 0 {
        return Err(CanvasRenderError::InvalidSceneInstance {
            object_id: object_id.into(),
            reason: "实例投影标志必须已定义且元数据保留分量必须为零",
        });
    }
    if finite {
        // bit2为内部工具显示色直通；所有三位组合都须保留精确整数。
        let interaction = instance.normal[1][3];
        if (0.0..=7.0).contains(&interaction) && interaction.fract() == 0.0 {
            return Ok(());
        }
        return Err(CanvasRenderError::InvalidSceneInstance {
            object_id: object_id.into(),
            reason: "实例交互标志必须是已定义的整数位集合",
        });
    }
    Err(CanvasRenderError::InvalidSceneInstance {
        object_id: object_id.into(),
        reason: "变换或法线逆矩阵产生非有限数值",
    })
}

#[cfg(test)]
mod debug_tool_tests {
    use super::*;
    #[test]
    fn e88_debug_tool_interaction_accepts_defined_bits_only_and_keeps_shadow_policy() {
        let mut instance = SceneInstance::new(rcmg_core::Mat4::IDENTITY, [1.0; 4]);
        for flags in 0..=7 {
            instance.normal[1][3] = flags as f32;
            validate_instance(&instance, "tool").unwrap();
        }
        for invalid in [-1.0, 3.5, 8.0, f32::NAN, f32::INFINITY] {
            instance.normal[1][3] = invalid;
            assert!(validate_instance(&instance, "tool").is_err());
        }
        instance.normal[1][3] = 4.0;
        instance.layer_data[2] = 4;
        assert!(
            validate_instance(&instance, "tool").is_err(),
            "工具直通位不得放松独立阴影规则"
        );
        instance.layer_data[2] = 0;
        instance.layer_data[3] = 1;
        assert!(
            validate_instance(&instance, "tool").is_err(),
            "不得放松元数据保留分量"
        );
    }
}
