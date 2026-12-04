//! 目录分类；作者旁车是独立 Data 格式，不能覆盖通用 JSON。
use super::AssetKind;
use std::path::Path;
pub(super) fn classify_asset(path: &Path) -> Option<AssetKind> {
    let extension = path.extension()?.to_string_lossy().to_ascii_lowercase();
    match extension.as_str() {
        "obj" | "fbx" | "gltf" | "glb" => Some(AssetKind::Model),
        "xmt" | "xmat" | "xor-material" | "mat" => Some(AssetKind::Material),
        "png" | "jpg" | "jpeg" | "bmp" | "tga" => Some(AssetKind::Texture),
        // HDR 是照明源；不得送入普通 RGBA8 材质导入器截断辐射值。
        // 当前环境由 typed EnvironmentImporter 消费，目录保留为原始 Data。
        "hdr" | "lightmap" | "heightfield" | "terraincontrol" => Some(AssetKind::Data),
        "wav" | "mp3" | "ogg" | "flac" => Some(AssetKind::Audio),
        "rs" | "py" | "lua" => Some(AssetKind::Script),
        "anim" => Some(AssetKind::Animation),
        "scene" => Some(AssetKind::Scene),
        "prefab" => Some(AssetKind::Prefab),
        "wgsl" | "glsl" | "hlsl" | "xsl" => Some(AssetKind::Shader),
        "meshlod" | "json" | "toml" | "ron" | "yaml" | "yml" => Some(AssetKind::Data),
        _ => None,
    }
}
