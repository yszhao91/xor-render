//! 编译期嵌入唯一登记表；菜单、别名识别和Schema路由不再分别维护31份列表。
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::OnceLock};

macro_rules! native_kinds {
    ($($variant:ident => $id:literal),+ $(,)?) => {
        /// 有限且稳定的原生类型；不是任意字符串或可执行脚本。
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        pub enum NativeKind { $(#[serde(rename=$id)] $variant),+ }
        impl NativeKind {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub fn id(self) -> &'static str { match self { $(Self::$variant => $id),+ } }
        }
    };
}
native_kinds! {
    Project => "xor.project", Scene => "xor.scene", Model => "xor.model",
    Assembly => "xor.assembly", Sketch => "xor.sketch", Constraint => "xor.constraint",
    Generator => "xor.generator", Study => "xor.study", Drawing => "xor.drawing",
    Material => "xor.material", EngineeringMaterial => "xor.engineering-material",
    PhysicsMaterial => "xor.physics-material", Texture => "xor.texture", Skeleton => "xor.skeleton",
    Animation => "xor.animation", AnimationGraph => "xor.animation-graph", Behavior => "xor.behavior",
    Sequence => "xor.sequence", AudioGraph => "xor.audio-graph", Effect => "xor.effect", Ui => "xor.ui",
    Terrain => "xor.terrain", Environment => "xor.environment", Vegetation => "xor.vegetation",
    Table => "xor.table", Schedule => "xor.schedule", Events => "xor.events", Run => "xor.run",
    State => "xor.state", Result => "xor.result", Report => "xor.report",
    DirectModel => "xor.direct-model", ParametricModel => "xor.parametric-model",
}
/// 纯发现信息；图形编辑器/求解器的执行资格由消费者另行发布。
#[derive(Debug, Deserialize, Serialize)]
pub struct FormatInfo {
    pub id: NativeKind,
    pub title: String,
    pub suffix: String,
    pub aliases: Vec<String>,
    pub icon: String,
    pub menu_icon: String,
    pub group: String,
    /// 旧容器可继续识别，但不得再作为含义不明确的新建模板。
    #[serde(default = "default_creatable")]
    pub creatable: bool,
}
fn default_creatable() -> bool {
    true
}
impl NativeKind {
    pub fn info(self) -> &'static FormatInfo {
        catalog()
            .iter()
            .find(|e| e.id == self)
            .expect("内置类型均有登记")
    }
    /// 三个原作者继续走各自Reader/Writer，其余类型是版本化结构化源。
    pub fn is_source(self) -> bool {
        !matches!(
            self,
            Self::Project | Self::Scene | Self::Model | Self::DirectModel | Self::ParametricModel
        )
    }
}
pub fn catalog() -> &'static [FormatInfo] {
    static CATALOG: OnceLock<Vec<FormatInfo>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        #[derive(Deserialize)]
        struct Catalog {
            native_formats: Vec<FormatInfo>,
        }
        serde_json::from_str::<Catalog>(include_str!("../formats/catalog.json"))
            .expect("内置登记表必须通过CI合同")
            .native_formats
    })
}
/// 仅匹配当前/正式别名；旧复合文件名仍由原Reader的兼容入口识别。
pub fn kind_for_path(path: &Path) -> Option<NativeKind> {
    let ext = path.extension()?.to_str()?;
    catalog()
        .iter()
        .find(|entry| {
            std::iter::once(&entry.suffix)
                .chain(&entry.aliases)
                .any(|suffix| suffix.trim_start_matches('.').eq_ignore_ascii_case(ext))
        })
        .map(|e| e.id)
}
