//! 线性/空间实际Compute共用对象48B定义，不在消费者复制身份ABI。
pub(in crate::canvas_wgpu::scene) fn source(spatial: bool) -> String {
    source_with_occlusion(spatial, false)
}
pub(in crate::canvas_wgpu::scene) fn source_with_occlusion(spatial: bool, query: bool) -> String {
    [
        include_str!("../shaders/object_metadata.wgsl"),
        if spatial || query {
            "const FUSE_SMALL = false;"
        } else {
            "override FUSE_SMALL: bool = false;"
        },
        // 同一设备的诊断基线沿用上版全局前缀，不增加运行期 PSO。
        if cfg!(debug_assertions)
            && std::env::var("XOR_RENDER_SUN_STUDY")
                .is_ok_and(|v| matches!(v.as_str(), "original" | "global_prefix"))
        {
            "const LOCAL_PREFIX = false;"
        } else {
            "const LOCAL_PREFIX = true;"
        },
        include_str!("../shaders/visibility_compute.wgsl"),
        include_str!("../shaders/instance_order.wgsl"),
        &include_str!("../shaders/hlod_cut.wgsl")
            .replace("HLOD_RESERVED", "reserved")
            .replace("HLOD_FIRST_RECORD", "params.counts.y"),
        include_str!("../shaders/visibility_distance.wgsl"),
        if query {
            include_str!("../shaders/occlusion_interval.wgsl")
        } else {
            ""
        },
        if query {
            include_str!("../shaders/occlusion_query.wgsl")
        } else {
            include_str!("../shaders/occlusion_disabled.wgsl")
        },
        if spatial {
            include_str!("../shaders/visibility_hierarchy.wgsl")
        } else {
            ""
        },
    ]
    .join("\n")
}
