//! 实际设备能力回退的诊断消息；不承担设备准入或资源创建。
use crate::production::ProductionRendererConfig;
pub(super) fn messages(
    config: ProductionRendererConfig,
    gpu_timestamps: bool,
    visibility_enabled: bool,
    spatial_enabled: bool,
    lod_enabled: bool,
    multi_draw_enabled: bool,
) -> Vec<String> {
    let mut degradations = if gpu_timestamps {
        Vec::new()
    } else {
        vec!["共享设备未启用 GPU 时间戳查询；仅报告 CPU 命令编码耗时".into()]
    };
    if config.gpu_spatial_visibility && !spatial_enabled {
        degradations.push(if lod_enabled {
            "当前使用逐实例 GPU LOD 筛选，未执行独立空间树遍历".into()
        } else if visibility_enabled {
            "空间遍历需要获准的八个 Compute Storage/十个绑定；当前降为线性 GPU 筛选".into()
        } else {
            "空间遍历需要启用 GPU 可见性；当前保持直接路径".into()
        });
    }
    if config.gpu_mesh_lod && !lod_enabled {
        degradations.push(
            "逐实例GPU LOD需要启用GPU可见性及获准的八个Storage/十个绑定；当前仅原几何".into(),
        );
    }
    if config.gpu_multi_draw && !multi_draw_enabled {
        degradations.push(
            "GPU合批提交需要共享设备工厂、获准的间接首实例与多绘制能力及实例索引验证；当前保持逐批提交".into(),
        );
    }
    degradations
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_lod_route_is_distinct_from_an_unsupported_device() {
        let config = ProductionRendererConfig {
            gpu_spatial_visibility: true,
            gpu_mesh_lod: true,
            ..Default::default()
        };
        let lod = messages(config, true, true, false, true, true);
        assert_eq!(lod.len(), 1);
        assert!(lod[0].contains("逐实例 GPU LOD"));
        let missing = messages(config, true, true, false, false, true);
        assert!(missing[0].contains("Compute Storage"));
    }
}
