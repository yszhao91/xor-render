use super::{bounds, ImportedTileset};
use rcmg_core::Mat4;
use rcmg_spatial::tile_hierarchy::{TileHierarchy, TileNode};
use serde::Deserialize;

#[derive(Deserialize)]
struct Asset {
    version: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Document {
    asset: Asset,
    #[serde(default)]
    extras: Option<super::reference::ReferenceExtras>,
    geometric_error: f64,
    #[serde(default)]
    extensions_required: Vec<String>,
    root: Node,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Node {
    bounding_volume: bounds::Bounds,
    geometric_error: f64,
    transform: Option<[f64; 16]>,
    refine: Option<String>,
    content: Option<Content>,
    contents: Option<serde_json::Value>,
    implicit_tiling: Option<serde_json::Value>,
    viewer_request_volume: Option<serde_json::Value>,
    #[serde(default)]
    children: Vec<Node>,
}
#[derive(Deserialize)]
struct Content {
    uri: String,
}

impl ImportedTileset {
    /// 最多 8 MiB 元数据；只准入本地相对 glb/glTF URI，不在此函数加载内容。
    /// JSON 深度、节点数及层次深度均有上限；未知必需扩展、ADD、implicit 明确拒绝。
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > 8 * 1024 * 1024 {
            return Err("瓦片元数据超过 8 MiB 预算".into());
        }
        let doc: Document =
            serde_json::from_slice(bytes).map_err(|e| format!("瓦片 JSON 无效: {e}"))?;
        if doc.asset.version != "1.1"
            || !doc.extensions_required.is_empty()
            || !doc.geometric_error.is_finite()
            || doc.geometric_error < 0.0
        {
            return Err("需要 3D Tiles 1.1、有限非负误差，且无未知必需扩展".into());
        }
        let mut nodes = Vec::new();
        let mut transforms = Vec::new();
        let reference = doc.extras.unwrap_or_default().checked()?;
        append(doc.root, Mat4::IDENTITY, "", 0, &mut nodes, &mut transforms)?;
        Ok(Self {
            hierarchy: TileHierarchy::new(nodes, 0)?,
            reference,
            transforms,
        })
    }
}

fn append(
    node: Node,
    parent: Mat4<f64>,
    inherited: &str,
    depth: usize,
    nodes: &mut Vec<TileNode>,
    transforms: &mut Vec<Mat4<f64>>,
) -> Result<usize, String> {
    if depth > 64 || nodes.len() >= 100_000 {
        return Err("瓦片树超过层次/节点预算".into());
    }
    let refine = node.refine.as_deref().unwrap_or(inherited);
    if refine != "REPLACE"
        || node.contents.is_some()
        || node.implicit_tiling.is_some()
        || node.viewer_request_volume.is_some()
    {
        return Err("当前仅支持显式 REPLACE 单内容；ADD/多内容/implicit/请求范围尚未接入".into());
    }
    let transform = parent * bounds::matrix(node.transform)?;
    let (center, radius) = bounds::sphere(&node.bounding_volume, transform)?;
    let error = node.geometric_error * bounds::scale(transform);
    let content = node.content.map(|c| local_uri(c.uri)).transpose()?;
    let index = nodes.len();
    nodes.push(TileNode {
        center,
        radius,
        geometric_error: error,
        content,
        children: Vec::new(),
    });
    transforms.push(transform);
    for child in node.children {
        let child = append(child, transform, refine, depth + 1, nodes, transforms)?;
        nodes[index].children.push(child);
    }
    Ok(index)
}

fn local_uri(uri: String) -> Result<String, String> {
    if uri.is_empty()
        || uri.contains(['\\', ':', '%', '?', '#'])
        || uri.chars().any(char::is_control)
        || uri
            .split('/')
            .any(|p| p.is_empty() || p == "." || p == ".." || p.ends_with([' ', '.']))
        || !(uri.ends_with(".glb") || uri.ends_with(".gltf"))
    {
        return Err(format!("瓦片内容须为安全的相对 glTF 路径: {uri}"));
    }
    Ok(uri)
}
