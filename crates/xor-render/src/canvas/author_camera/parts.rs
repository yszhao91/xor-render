//! 同次作者解析的内部数学值；P只用于后端内部，不进入作者wire。
use rcmg_core::Mat4;
use rcmg_game::Vec3;

pub(crate) struct ResolvedAuthorCamera {
    pub(crate) eye: Vec3,
    pub(crate) forward: Vec3,
    pub(crate) up: Vec3,
    // 关闭GPU后端时仅消费组合VP；保留同次解析的P供GPU级联拟合使用。
    #[cfg_attr(not(feature = "wgpu-backend"), allow(dead_code))]
    pub(crate) projection: Mat4,
    pub(crate) view_projection: Mat4,
}
