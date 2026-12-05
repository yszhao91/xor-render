//! LOD实际Select/Count源统一拼接对象32B定义；不能只改CPU结构。
pub(super) fn select() -> String {
    [
        include_str!("../../shaders/object_metadata.wgsl"),
        include_str!("../../shaders/lod_interval.wgsl"),
        include_str!("../../shaders/lod_metric.wgsl"),
        include_str!("../../shaders/lod_select.wgsl"),
    ]
    .join("\n")
}
pub(in crate::canvas_wgpu::scene::visibility) fn count() -> String {
    count_with_occlusion(false)
}
pub(in crate::canvas_wgpu::scene) fn count_with_occlusion(query: bool) -> String {
    [
        include_str!("../../shaders/object_metadata.wgsl"),
        include_str!("../../shaders/lod_count.wgsl"),
        &include_str!("../../shaders/hlod_cut.wgsl")
            .replace("HLOD_RESERVED", "route")
            .replace("HLOD_FIRST_RECORD", "params.levels[0].w"),
        include_str!("../../shaders/visibility_distance.wgsl"),
        if query {
            include_str!("../../shaders/occlusion_interval.wgsl")
        } else {
            ""
        },
        if query {
            include_str!("../../shaders/occlusion_query.wgsl")
        } else {
            include_str!("../../shaders/occlusion_disabled.wgsl")
        },
    ]
    .join("\n")
}
