//! 筛选与光栅共用对象和材质定义，避免Storage数组步长漂移。
pub(super) fn selection() -> String {
    [
        include_str!("../shaders/object_metadata.wgsl"),
        include_str!("../shaders/material_parameters.wgsl"),
        include_str!("shaders/seed_select.wgsl"),
    ]
    .join("\n")
}
