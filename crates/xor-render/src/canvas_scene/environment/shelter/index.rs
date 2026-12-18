//! 使用已有RCMG BVH的中位数构建；无栈前序遍历，精确世界包围盒不经f32往返。
use super::{CanvasShelterVolume, CanvasWeatherPortal};
use rcmg_core::XYZ;
use rcmg_geometry::AABB;
use rcmg_spatial::{BVHNode, BvhBuildOptions, BvhBuildStrategy, BVH};
// 保留原天气宿主请求额度；通用BVH不持有此产品策略。
const MAX_WEATHER_REGIONS: usize = 65_536;
type Bounds = ([f64; 3], [f64; 3]);
#[derive(Clone, Debug)]
pub(crate) struct RegionNode {
    pub bounds: Bounds,
    pub escape: usize,
    pub source: Option<usize>,
}
#[derive(Clone, Debug)]
pub(super) struct ShelterIndex {
    pub(super) nodes: Vec<RegionNode>,
    weather: Option<Vec<RegionNode>>,
    pub(super) count: usize,
    pub(super) surface_count: usize,
    pub(super) has_sky: bool,
}
impl ShelterIndex {
    pub(super) fn build(
        volumes: &[CanvasShelterVolume],
        portals: &[CanvasWeatherPortal],
    ) -> Result<Self, &'static str> {
        if volumes.len().saturating_add(portals.len()) > MAX_WEATHER_REGIONS {
            return Err("天气空间对象超过公共BVH条目预算");
        }
        let exact: Vec<Bounds> = volumes
            .iter()
            .map(CanvasShelterVolume::bounds)
            .chain(portals.iter().map(CanvasWeatherPortal::bounds))
            .collect::<Result<_, _>>()?;
        if exact.is_empty() {
            return Ok(Self {
                nodes: vec![],
                weather: None,
                count: 0,
                surface_count: 0,
                has_sky: false,
            });
        }
        let anchor = exact[0].0;
        let bound = |p: [f64; 3]| {
            XYZ::new(
                (p[0] - anchor[0]) as f32,
                (p[1] - anchor[1]) as f32,
                (p[2] - anchor[2]) as f32,
            )
        };
        let coarse = exact
            .iter()
            .map(|(a, b)| {
                AABB::try_from_min_max(bound(*a), bound(*b)).map_err(|_| "天气索引区域跨度无法表示")
            })
            .collect::<Result<Vec<_>, _>>()?;
        let tree = BVH::try_build_with_options(
            &coarse,
            BvhBuildOptions {
                max_leaf_size: 1,
                strategy: BvhBuildStrategy::Median,
            },
            MAX_WEATHER_REGIONS,
        )
        .map_err(|_| "无法建立天气空间索引")?;
        let mut nodes = Vec::with_capacity(tree.nodes().len());
        flatten(tree.nodes(), 0, &exact, &mut nodes);
        let count = volumes.iter().filter(|v| v.blocks_weather).count();
        // 听者、门窗只在 CPU 使用。光学和降水共用一棵裁剪后的区域树。
        let surface_count = volumes.iter().filter(|v| v.affects_surface()).count();
        let weather = if surface_count == exact.len() {
            None
        } else {
            let mut picked = Vec::with_capacity(surface_count.saturating_mul(2).saturating_sub(1));
            prune(&nodes, 0, volumes, &mut picked);
            Some(picked)
        };
        Ok(Self {
            nodes,
            weather,
            count,
            surface_count,
            has_sky: volumes.iter().any(|v| v.sky_visibility < 1.),
        })
    }
    pub(super) fn weather_nodes(&self) -> &[RegionNode] {
        self.weather.as_deref().unwrap_or(&self.nodes)
    }
    pub(super) fn visit(&self, p: [f64; 3], f: impl FnMut(usize) -> bool) {
        Self::visit_nodes(&self.nodes, p, f)
    }
    pub(super) fn visit_weather(&self, p: [f64; 3], f: impl FnMut(usize) -> bool) {
        Self::visit_nodes(self.weather_nodes(), p, f)
    }
    fn visit_nodes(nodes: &[RegionNode], p: [f64; 3], mut f: impl FnMut(usize) -> bool) {
        let mut i = 0;
        while let Some(n) = nodes.get(i) {
            if !(0..3).all(|d| p[d] >= n.bounds.0[d] && p[d] <= n.bounds.1[d]) {
                i = n.escape;
                continue;
            }
            if n.source.is_some_and(|s| !f(s)) {
                break;
            }
            i += 1;
        }
    }
}
fn flatten(tree: &[BVHNode], id: usize, exact: &[Bounds], out: &mut Vec<RegionNode>) -> Bounds {
    let i = out.len();
    out.push(RegionNode {
        bounds: ([0.; 3], [0.; 3]),
        escape: 0,
        source: None,
    });
    let bounds = match &tree[id] {
        BVHNode::Leaf {
            primitive_indices, ..
        } => {
            let source = primitive_indices[0];
            out[i].source = Some(source);
            exact[source]
        }
        BVHNode::Internal { left, right, .. } => {
            let (a, b) = flatten(tree, *left, exact, out);
            let (c, d) = flatten(tree, *right, exact, out);
            (
                std::array::from_fn(|j| a[j].min(c[j])),
                std::array::from_fn(|j| b[j].max(d[j])),
            )
        }
    };
    out[i].bounds = bounds;
    out[i].escape = out.len();
    bounds
}

fn prune(
    nodes: &[RegionNode],
    i: usize,
    volumes: &[CanvasShelterVolume],
    out: &mut Vec<RegionNode>,
) -> Option<Bounds> {
    let node = &nodes[i];
    if let Some(id) = node.source {
        if !volumes
            .get(id)
            .is_some_and(CanvasShelterVolume::affects_surface)
        {
            return None;
        }
        let mut n = node.clone();
        n.escape = out.len() + 1;
        out.push(n);
        return Some(node.bounds);
    }
    let here = out.len();
    out.push(node.clone());
    let left = prune(nodes, i + 1, volumes, out);
    let right = prune(nodes, nodes[i + 1].escape, volumes, out);
    let bounds = match (left, right) {
        (Some((a, b)), Some((c, d))) => (
            std::array::from_fn(|j| a[j].min(c[j])),
            std::array::from_fn(|j| b[j].max(d[j])),
        ),
        (Some(v), None) | (None, Some(v)) => v,
        (None, None) => {
            out.truncate(here);
            return None;
        }
    };
    out[here].escape = out.len();
    out[here].bounds = bounds;
    Some(bounds)
}
