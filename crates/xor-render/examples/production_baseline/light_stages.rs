//! 旧二进制没有目录variant；只用原公开serde名字识别已声明的新阶段。
use xor_render::production::ProductionPass;

pub(crate) const DIRECTORY_STAGES: [&str; 3] = [
    "LocalLightClusterCount",
    "LocalLightClusterScan",
    "LocalLightClusterScatter",
];

pub(crate) fn directory_stage(pass: ProductionPass) -> Option<usize> {
    let name = serde_json::to_value(pass).expect("公开Pass枚举必须可序列化");
    DIRECTORY_STAGES
        .iter()
        .position(|stage| name.as_str() == Some(*stage))
}

pub(crate) fn is_light_pass(pass: ProductionPass) -> bool {
    pass == ProductionPass::LocalLightTiles || directory_stage(pass).is_some()
}
