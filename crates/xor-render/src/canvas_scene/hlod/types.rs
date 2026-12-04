//! 原 Scene 的 HLOD 作者数据；不承载代理生成或运行期资产权威。

/// 一个静态细节组及其作者代理；精确工具与独立阴影始终绘制原件。
/// 所有成员仍驻留。距离为世界单位的组 AABB 最近距离，首层使用原子硬切换。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasHlodGroup {
    /// 稳定组身份；不依赖对象在场景数组中的下标。
    pub id: String,
    /// 已有作者对象的身份；其真实网格/材质就是远景代理。
    pub proxy_object: String,
    /// 本组直接拥有的原件；不同组不能共享终端原件。
    pub fine_objects: Vec<String>,
    /// 可嵌套的子组身份；严格单父森林，父代理选中时替代完整子树。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<String>,
    /// 世界单位距离；接触阈值与不确定边界均保留原件。
    pub switch_distance: f32,
    /// 由冷编译/原作者 Operation 捕获；None 或源变化时保守使用原件。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_proof: Option<CanvasHlodSourceProof>,
}

/// 源目录、实际几何/材质闭包与变换的摘要，不是代理图像精度证明。
/// 用户无需填写摘要；未知算法版本不得按已有证明使用。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CanvasHlodSourceProof {
    /// 唯一已实现算法为 VERSION；未知值必须在冷准入阶段拒绝。
    pub version: u8,
    /// 原冷编译流程生成的实际来源SHA-256，不作为代理质量保证。
    pub digest: [u8; 32],
}

impl CanvasHlodSourceProof {
    /// 首个已实现冷来源摘要算法，版本与运行包目录一起保存。
    pub const VERSION: u8 = 1;
}

pub(crate) const MAX_GROUPS: usize = 4096;
pub(crate) const MAX_DEPTH: u8 = 32;
pub(crate) const MAX_REFERENCES: usize = 1_048_576;
