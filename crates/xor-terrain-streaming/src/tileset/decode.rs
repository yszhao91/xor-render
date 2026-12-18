use super::pages::{Coverage, Directory, PageDescriptor};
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
    extras: Option<serde_json::Value>,
}

impl ImportedTileset {
    /// 最多 8 MiB 元数据；准入本地 glTF 和带预算的内容寻址外部索引，不在此函数加载内容。
    /// JSON 深度、节点数及层次深度均有上限；未知必需扩展、ADD、implicit 明确拒绝。
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        Ok(Self::decode(bytes, Mat4::IDENTITY, false)?.0)
    }
    pub(super) fn decode(
        bytes: &[u8],
        base: Mat4<f64>,
        external: bool,
    ) -> Result<(Self, Option<Coverage>), String> {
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
        let mut extras = doc.extras.unwrap_or_default();
        let closed_surface = extras.xor_closed_surface_v1.take();
        let coverage = extras.xor_page_coverage_v1.take();
        let reference = extras.checked()?;
        if external {
            if doc.root.transform.is_some()
                || doc.root.content.is_some()
                || closed_surface.is_some()
                || doc.root.geometric_error != doc.geometric_error
            {
                return Err("外部索引需要无变换、无内容的等误差结构根".into());
            }
        } else if coverage.is_some() {
            return Err("入口清单不能冒充子页".into());
        }
        let mut directory = Directory::default();
        append(
            doc.root,
            base,
            "",
            0,
            &mut nodes,
            &mut transforms,
            &mut directory,
        )?;
        let hierarchy = TileHierarchy::new(nodes, 0)?;
        if let Some(surface) = &closed_surface {
            reference.as_ref().ok_or("封闭表面必须声明参考系与单位")?;
            surface.validate(&hierarchy)?;
        }
        if external || !directory.pages.is_empty() {
            reference.as_ref().ok_or("分页清单必须声明参考系与单位")?;
            directory.validate(&hierarchy, closed_surface.as_ref(), coverage.as_ref())?;
        }
        Ok((
            Self {
                directory,
                hierarchy,
                closed_surface,
                reference,
                transforms,
            },
            coverage,
        ))
    }
}

fn append(
    node: Node,
    parent: Mat4<f64>,
    inherited: &str,
    depth: usize,
    nodes: &mut Vec<TileNode>,
    transforms: &mut Vec<Mat4<f64>>,
    directory: &mut Directory,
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
    let index = nodes.len();
    let content = if let Some(c) = node.content {
        let marker = c.extras.as_ref().and_then(|e| e.get("xor_page_v1"));
        if let Some(value) = marker {
            let page: PageDescriptor = serde_json::from_value(value.clone())
                .map_err(|e| format!("外部页预算无效: {e}"))?;
            if !node.children.is_empty() || node.transform.is_some() {
                return Err("外部清单引用不能带 children 或 transform".into());
            }
            directory.register(index, &c.uri, page)?;
            Some(c.uri)
        } else {
            Some(local_uri(c.uri)?)
        }
    } else {
        None
    };
    directory.record(index)?;
    nodes.push(TileNode {
        center,
        radius,
        geometric_error: error,
        content,
        children: Vec::new(),
    });
    transforms.push(transform);
    for child in node.children {
        let child = append(
            child,
            transform,
            refine,
            depth + 1,
            nodes,
            transforms,
            directory,
        )?;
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
