//! 合成基线参数与资源边界，不允许无界采样。

use serde::Serialize;
use std::path::PathBuf;
#[path = "arguments/parse.rs"]
mod parse;
#[cfg(test)]
#[path = "arguments/tests.rs"]
mod tests;
#[path = "arguments/validation.rs"]
mod validation;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ChangeCase {
    Stable,
    Camera,
    Selection,
    Transform,
    Material,
    Geometry,
    Asset,
}

/// layered保持相近屏幕覆盖并分开真实深度，full作为全部深度命中的成本对照。
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum LightLayout {
    Layered,
    Full,
}

/// 只调整原八层灯的作者顺序；位置、身份与能量保持同一集合。
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum LightOrder {
    Interleaved,
    Grouped,
}

#[derive(Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum EnvironmentChoice {
    Preview,
    Disabled,
    Hdr,
}

#[derive(Serialize)]
pub(super) struct Arguments {
    pub instances: usize,
    /// 相同纹理/PSO 下的不同数值材质数量，用于测量参数拉取与合批。
    pub material_variants: usize,
    pub frames: usize,
    pub warmup: usize,
    pub size: u32,
    /// 显式轴覆盖size；缺省仍为原平方尺寸。
    pub width: Option<u32>,
    pub height: Option<u32>,
    /// 同一场景、灯表与编码器中的真实水平视口数。
    pub views: u32,
    pub backend: String,
    pub case: ChangeCase,
    pub dry_run: bool,
    pub direct_visibility: bool,
    pub spatial_visibility: bool,
    pub scatter_uploads: bool,
    /// 有值时使用显式可见/远处簇，比例为输入合同，不冒充 GPU 回读数量。
    pub visible_percent: Option<usize>,
    pub update_percent: usize,
    /// 把稀疏更新均匀分散到来源集合，测量跨簇 refit。
    pub spread_updates: bool,
    pub display_style: String,
    pub force_rebuild: bool,
    pub delta: bool,
    /// 同一生产代码中约束设备配额，以测量属性实例流的真实降级路径。
    pub instance_attributes: bool,
    /// 先编码 N 帧再按序提交，测量真实上传重放；限于三个时间戳回读槽。
    pub deferred_frames: usize,
    pub local_lights: usize,
    pub light_depth: bool,
    /// 目录单独显式启用；已测Compute开销不强加给原深度路线。
    pub light_directory: bool,
    pub light_layout: LightLayout,
    pub light_order: LightOrder,
    pub environment: EnvironmentChoice,
    pub environment_source: Option<PathBuf>,
}

impl Default for Arguments {
    fn default() -> Self {
        Self {
            instances: 10_000,
            material_variants: 1,
            frames: 16,
            warmup: 4,
            size: 256,
            width: None,
            height: None,
            views: 1,
            backend: "primary".into(),
            case: ChangeCase::Stable,
            dry_run: false,
            direct_visibility: false,
            spatial_visibility: false,
            scatter_uploads: false,
            visible_percent: None,
            update_percent: 1,
            spread_updates: false,
            display_style: "shaded-edges".into(),
            force_rebuild: false,
            delta: false,
            instance_attributes: false,
            deferred_frames: 1,
            local_lights: 0,
            light_depth: false,
            light_directory: false,
            light_layout: LightLayout::Layered,
            light_order: LightOrder::Interleaved,
            environment: EnvironmentChoice::Preview,
            environment_source: None,
        }
    }
}

impl Arguments {
    pub(super) fn extent(&self) -> [u32; 2] {
        [
            self.width.unwrap_or(self.size),
            self.height.unwrap_or(self.size),
        ]
    }
}

pub(super) fn parse(args: impl Iterator<Item = String>) -> Result<Arguments, String> {
    parse::run(args)
}
