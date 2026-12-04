//! 使用已有RCMG BVH的中位数构建；无栈前序遍历，精确世界包围盒不经f32往返。
use super::{CanvasShelterVolume, CanvasWeatherPortal};
use xor_math::{
    spatial::{
        BVHNode, Bounds3, BoundsIndex3, BvhBuildOptions, BvhBuildStrategy, SpatialIndexLimits,
    },
    Vec3,
};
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
}
impl ShelterIndex {
    pub(super) fn build(
        volumes: &[CanvasShelterVolume],
        portals: &[CanvasWeatherPortal],
    ) -> Result<Self, &'static str> {
        let limits = SpatialIndexLimits::default();
        if volumes.len().saturating_add(portals.len()) > limits.max_bounds {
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
            });
        }
        let anchor = exact[0].0;
        let bound = |p: [f64; 3]| {
            Vec3::new(
                (p[0] - anchor[0]) as f32,
                (p[1] - anchor[1]) as f32,
                (p[2] - anchor[2]) as f32,
            )
        };
        let coarse = exact
            .iter()
            .map(|(a, b)| {
                Bounds3::new(bound(*a), bound(*b)).map_err(|_| "天气索引区域跨度无法表示")
            })
            .collect::<Result<Vec<_>, _>>()?;
        let tree = BoundsIndex3::build_with_options(
            &coarse,
            BvhBuildOptions {
                max_leaf_size: 1,
                strategy: BvhBuildStrategy::Median,
            },
            limits,
        )
        .map_err(|_| "无法建立天气空间索引")?;
        let mut nodes = Vec::with_capacity(tree.nodes().len());
        flatten(tree.nodes(), 0, &exact, &mut nodes);
        let count = volumes.iter().filter(|v| v.blocks_weather).count();
        let weather = if count == exact.len() {
            None
        } else {
            let mut picked = Vec::with_capacity(count.saturating_mul(2).saturating_sub(1));
            prune(&nodes, 0, volumes, &mut picked);
            Some(picked)
        };
        Ok(Self {
            nodes,
            weather,
            count,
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
        if !volumes.get(id).is_some_and(|v| v.blocks_weather) {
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
