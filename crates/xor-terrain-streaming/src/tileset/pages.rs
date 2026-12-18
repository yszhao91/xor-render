//! 本地 3D Tiles 外部清单。外部内容只负责阻挡细化，不能作为模型发布。
//! 页根继承锚块矩阵。逻辑先序号按未展开区间预留，与工作线程完成顺序无关。
use super::{ClosedSurface, ImportedTileset};
use rcmg_spatial::tile_hierarchy::{TileHierarchy, TileNode};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// bytes 是编码后文件长度，nodes 是此页递归展开后的节点数，不计结构根。
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageDescriptor {
    pub bytes: usize,
    pub nodes: usize,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Coverage {
    shadow_extents: Vec<usize>,
    leaf_spheres_m: BTreeMap<usize, Vec<[f64; 4]>>,
}

#[derive(Default, Clone)]
pub(super) struct Directory {
    pub pages: BTreeMap<usize, PageDescriptor>,
    names: BTreeSet<String>,
    ids: Vec<usize>,
    total: usize,
}

fn equal_bounds(a: &TileNode, b: &TileNode) -> bool {
    a.center == b.center && a.radius == b.radius && a.geometric_error == b.geometric_error
}

impl Directory {
    pub fn register(&mut self, i: usize, uri: &str, page: PageDescriptor) -> Result<(), String> {
        let digest = uri
            .strip_prefix("pg-")
            .and_then(|s| s.strip_suffix(".json"))
            .ok_or("外部索引须为同目录 pg-摘要.json")?;
        if digest.len() != 64
            || !digest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            || !(1..=1 << 20).contains(&page.bytes)
            || !(1..100_000).contains(&page.nodes)
            || !self.names.insert(uri.into())
        {
            return Err("外部索引摘要、唯一性或预算无效".into());
        }
        self.pages.insert(i, page);
        Ok(())
    }
    pub fn record(&mut self, i: usize) -> Result<(), String> {
        self.ids.push(self.total);
        self.total += self.pages.get(&i).map_or(1, |p| p.nodes);
        if self.total > 100_000 {
            return Err("索引展开超过十万节点预算".into());
        }
        Ok(())
    }

    pub fn validate(
        &self,
        tree: &TileHierarchy,
        surface: Option<&ClosedSurface>,
        coverage: Option<&Coverage>,
    ) -> Result<(), String> {
        let nodes = tree.nodes();
        if self.pages.contains_key(&0) {
            return Err("入口不能为外部引用".into());
        }
        for n in nodes {
            for &child in &n.children {
                if self.pages.contains_key(&child)
                    && (n.children.len() != 1
                        || n.content.is_none()
                        || !equal_bounds(n, &nodes[child]))
                {
                    return Err("外部页须为可绘锚点的唯一等界子块".into());
                }
            }
        }
        if let Some((shadow, groups)) = coverage
            .map(|c| (&c.shadow_extents, &c.leaf_spheres_m))
            .or_else(|| surface.map(|s| (&s.shadow_extents, &s.leaf_spheres_m)))
        {
            if shadow.windows(2).any(|p| p[0] >= p[1])
                || shadow
                    .iter()
                    .chain(groups.keys())
                    .any(|i| *i == 0 || *i >= nodes.len() || self.pages.contains_key(i))
            {
                return Err("页内覆盖索引须指向真实非根节点，投影序号须递增".into());
            }
        }
        Ok(())
    }
}

impl ImportedTileset {
    /// 是否来自分页入口。全部页就绪后仍保留同一请求策略。
    pub fn is_paged(&self) -> bool {
        !self.directory.names.is_empty()
    }
    /// 未展开外部引用的预算，普通 glTF 或已展开节点返回 None。
    pub fn page(&self, index: usize) -> Option<PageDescriptor> {
        self.directory.pages.get(&index).copied()
    }
    /// 完整逻辑先序中的位置。外部引用占据其第一个未来后代的位置，不是可绘对象。
    pub fn source_index(&self, index: usize) -> Option<usize> {
        self.directory.ids.get(index).copied()
    }
    /// 全部展开后的节点上界，用于限制驻留表。不会按这一数字预先读取数据。
    pub fn expanded_nodes(&self) -> usize {
        self.directory.total
    }
    /// 由宿主从同目录读取并校验 SHA-256 后，在后台构造候选快照。已绘制节点的物理索引不变。
    pub fn with_verified_page(&self, index: usize, bytes: &[u8]) -> Result<Self, String> {
        let spec = self.page(index).ok_or("无此待接入的外部页")?;
        if bytes.len() != spec.bytes {
            return Err("外部索引长度不符".into());
        }
        let (incoming, coverage) = Self::decode(bytes, self.transforms[index], true)?;
        let old = self.hierarchy.nodes();
        let local = incoming.hierarchy.nodes();
        if incoming.reference != self.reference
            || !equal_bounds(&old[index], &local[0])
            || incoming.directory.total != 1 + spec.nodes
            || local.len() > 4097
            || self.closed_surface.is_some() != coverage.is_some()
        {
            return Err("外部页参考系、锚界、覆盖证明或展开规模不符".into());
        }
        let anchor = old
            .iter()
            .position(|node| node.children == [index])
            .ok_or("无外部页锚点")?;
        let mut directory = self.directory.clone();
        directory.pages.remove(&index);
        for name in incoming.directory.names {
            if !directory.names.insert(name) {
                return Err("外部清单循环或重复引用".into());
            }
        }
        // 去掉无内容页根。首节点原位替换代理，其余节点仅追加。
        let map = |i: usize| if i == 1 { index } else { old.len() + i - 2 };
        let mut nodes = old.to_vec();
        let mut transforms = self.transforms.clone();
        nodes[anchor].children = local[0].children.iter().copied().map(map).collect();
        for (j, n) in local.iter().enumerate().skip(1) {
            let mut node = n.clone();
            for c in &mut node.children {
                *c = map(*c);
            }
            if j == 1 {
                nodes[index] = node;
                transforms[index] = incoming.transforms[j];
            } else {
                nodes.push(node);
                transforms.push(incoming.transforms[j]);
                directory
                    .ids
                    .push(self.directory.ids[index] + incoming.directory.ids[j] - 1);
            }
            if let Some(p) = incoming.directory.pages.get(&j) {
                directory.pages.insert(map(j), *p);
            }
        }
        let hierarchy = TileHierarchy::new(nodes, 0)?;
        let mut closed_surface = self.closed_surface.clone();
        if let (Some(surface), Some(c)) = (&mut closed_surface, coverage) {
            if !c.shadow_extents.is_empty()
                && surface.shadow_extents.binary_search(&anchor).is_err()
            {
                return Err("投影依赖缺少页外祖先".into());
            }
            surface
                .shadow_extents
                .extend(c.shadow_extents.into_iter().map(map));
            surface.shadow_extents.sort_unstable();
            surface
                .leaf_spheres_m
                .extend(c.leaf_spheres_m.into_iter().map(|(i, v)| (map(i), v)));
            surface.validate(&hierarchy)?;
        }
        Ok(Self {
            directory,
            hierarchy,
            transforms,
            closed_surface,
            reference: self.reference.clone(),
        })
    }
}
