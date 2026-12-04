use super::{TileHierarchy, TileNode, TileProjection, TileView};

impl TileHierarchy {
    /// 冷准入：最多十万节点、64 层；拒绝循环、共享子节点及孤立节点。
    /// 不同节点可引用同一内容 URI（实例复用），身份由节点索引而非路径区分。
    pub fn new(nodes: Vec<TileNode>, root: usize) -> Result<Self, String> {
        if nodes.is_empty() || nodes.len() > 100_000 || root >= nodes.len() {
            return Err("瓦片树节点数或根索引无效".into());
        }
        let mut seen = vec![false; nodes.len()];
        let mut pending = vec![(root, 0)];
        let mut references = 0usize;
        while let Some((index, depth)) = pending.pop() {
            if index >= nodes.len() || depth > 64 || seen[index] {
                return Err("瓦片树存在非法索引、循环、共享子节点或超深层次".into());
            }
            seen[index] = true;
            let node = &nodes[index];
            if node.center.iter().any(|x| !x.is_finite())
                || !node.radius.is_finite()
                || node.radius < 0.0
                || !node.geometric_error.is_finite()
                || node.geometric_error < 0.0
                || (node.content.is_none() && node.children.is_empty())
            {
                return Err(format!("瓦片 {index} 的空间范围、误差或内容无效"));
            }
            if node.content.as_ref().is_some_and(String::is_empty) {
                return Err("瓦片内容身份为空".into());
            }
            references = references.saturating_add(node.children.len());
            if references >= nodes.len() {
                return Err("瓦片子节点引用超出树预算".into());
            }
            pending.extend(node.children.iter().map(|child| (*child, depth + 1)));
        }
        if seen.contains(&false) {
            return Err("瓦片树存在不可达节点".into());
        }
        Ok(Self { nodes, root })
    }
}

impl TileView {
    pub(super) fn validate(&self) -> Result<(), String> {
        let projection_valid = match self.projection {
            TileProjection::Perspective {
                vertical_fov_radians: fov,
            } => fov.is_finite() && fov > 0.0 && fov < std::f64::consts::PI,
            TileProjection::Orthographic {
                vertical_size: size,
            } => size.is_finite() && size > 0.0,
        };
        if !projection_valid
            || self.position.iter().any(|x| !x.is_finite())
            || self.height_pixels == 0
            || !self.maximum_error_pixels.is_finite()
            || self.maximum_error_pixels <= 0.0
        {
            return Err("瓦片选择视图的投影、位置、像素高度或误差无效".into());
        }
        Ok(())
    }
}
