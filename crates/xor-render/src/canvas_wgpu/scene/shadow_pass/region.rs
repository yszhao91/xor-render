//! 光源空间的保守重绘域。只接受正交方向光，缺失支持盒、非仿射或满屏一律整层更新。
use super::super::mesh::SceneMesh;
mod sparse;
type Matrix = [[f32; 4]; 4];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}
impl Rect {
    pub fn ndc(self, size: u32) -> [f64; 4] {
        let unit = 2. / f64::from(size);
        [
            f64::from(self.x) * unit - 1.,
            1. - f64::from(self.y + self.height) * unit,
            f64::from(self.x + self.width) * unit - 1.,
            1. - f64::from(self.y) * unit,
        ]
    }
}

/// 由已有的全 LOD、全相位局部盒计算光源窗口。局部长度用 m，传到光源 NDC 后无量纲。
fn include(
    bounds: &mut [f64; 4],
    light: Matrix,
    model: Matrix,
    min: [f32; 4],
    max: [f32; 4],
) -> Option<()> {
    if !model
        .iter()
        .flatten()
        .chain(light.iter().flatten())
        .all(|v| v.is_finite())
        || (0..4)
            .any(|i| model[i][3] != (i == 3) as u8 as f32 || light[i][3] != (i == 3) as u8 as f32)
    {
        return None;
    }
    for axis in 0..2 {
        let mut lo = 0.;
        let mut hi = 0.;
        let mut magnitude = 1.;
        for i in 0..4 {
            let (a, b) = if i == 3 {
                (1., 1.)
            } else {
                (f64::from(min[i]), f64::from(max[i]))
            };
            if !a.is_finite() || !b.is_finite() || a > b {
                return None;
            }
            let mut coefficient = 0.;
            for r in 0..4 {
                let term = f64::from(light[r][axis]) * f64::from(model[i][r]);
                coefficient += term;
                magnitude += term.abs() * a.abs().max(b.abs());
            }
            lo += (a * coefficient).min(b * coefficient);
            hi += (a * coefficient).max(b * coefficient);
        }
        // 与子块裁剪同样覆盖大坐标平移相消的运算项绝对误差。
        let eps = magnitude * 0.00001;
        bounds[axis] = bounds[axis].min(lo - eps);
        bounds[axis + 2] = bounds[axis + 2].max(hi + eps);
    }
    Some(())
}

fn pixels(bounds: [f64; 4], size: u32) -> Option<Rect> {
    footprint(bounds, size).filter(|r| r.width < size || r.height < size)
}
fn footprint([left, bottom, right, top]: [f64; 4], size: u32) -> Option<Rect> {
    if left > right || bottom > top || size == 0 {
        return None;
    }
    let pixel = |v: f64| (v + 1.) * 0.5 * f64::from(size);
    // 外扩一个纹素，包含像素中心舍入及图元边界。PCF 读取的是更新后的同一张完整深度图。
    let low = |v| ((pixel(v).floor() as u32).saturating_sub(1)).min(size);
    // 先在有符号坐标中扩边，再裁剪。先转 u32 会让远离左边或上边的树冠粘在第一个纹素上。
    let high = |v| ((pixel(v).ceil() + 1.) as u32).min(size);
    let x = low(left);
    let y = low(-top);
    let width = high(right).saturating_sub(x);
    let height = high(-bottom).saturating_sub(y);
    (width > 0 && height > 0).then_some(Rect {
        x,
        y,
        width,
        height,
    })
}

pub(super) fn wind_rect(mesh: &SceneMesh, light: Matrix, size: u32) -> Option<Rect> {
    let mut bounds = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    project_wind(mesh, light, u64::MAX, |b| {
        for axis in 0..2 {
            bounds[axis] = bounds[axis].min(b[axis]);
            bounds[axis + 2] = bounds[axis + 2].max(b[axis + 2]);
        }
    })?;
    pixels(bounds, size)
}

/// 返回 None 要求整层重绘。空数组表示已经证明整层没有被风动包围盒覆盖。
pub(super) fn wind_regions(
    mesh: &SceneMesh,
    light: Matrix,
    size: u32,
    changed_recipes: u64,
    receiver: Option<[u32; 4]>,
) -> Option<[Option<Rect>; 2]> {
    if size == 0 {
        return None;
    }
    let mut regions = sparse::Regions::new(super::super::split_light::kernel::selected().dirty);
    project_wind(mesh, light, changed_recipes, |bounds| {
        if let Some(rect) =
            footprint(bounds, size).and_then(|r| super::footprint::clip(r, receiver))
        {
            regions.insert(rect, size);
        }
    })?;
    regions.plan(size)
}

fn project_wind(
    mesh: &SceneMesh,
    light: Matrix,
    changed_recipes: u64,
    mut visit: impl FnMut([f64; 4]),
) -> Option<()> {
    for batch in &mesh.batches {
        // 只缩小失效范围。清除后仍重画与矩形相交的所有投影者，包括未变化的树和地面。
        let Some(recipe) = batch.wind_recipe else {
            continue;
        };
        if !batch.casts_shadow || changed_recipes & (1 << (recipe % 64)) == 0 {
            continue;
        }
        for slot in batch.instances.clone() {
            let source = mesh.lod.sources.get(slot as usize)?;
            if source.levels[3] < 1f32.to_bits() {
                return None;
            }
            let mut projected = [
                f64::INFINITY,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::NEG_INFINITY,
            ];
            include(
                &mut projected,
                light,
                mesh.instances.get(slot as usize)?.model,
                source.local_min,
                source.local_max,
            )?;
            visit(projected);
        }
    }
    Some(())
}

/// 在原 pass 内用无偏移的深度写入恢复局部远平面，避免新增深度副本与跨帧拷贝。
pub(in crate::canvas_wgpu::scene) fn reset_pipeline(device: &wgpu::Device) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Xor shadow rect reset"),
        source: wgpu::ShaderSource::Wgsl(
            r#"
@vertex fn vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32>{
    let p=array(vec2<f32>(-1.,-1.),vec2<f32>(3.,-1.),vec2<f32>(-1.,3.));
    return vec4<f32>(p[i],1.,1.);
}"#
            .into(),
        ),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Xor shadow depth rect reset"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: None,
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn off_map_rejection_and_one_texel_guard_are_symmetric() {
        // 16 纹素一级的 NDC 间隔为 1/8。离图两格的投影不产生伪脏条，离图半格仍更新边缘。
        for (axis, sign, edge) in [(0, -1., 0), (0, 1., 15), (1, 1., 0), (1, -1., 15)] {
            let point = |distance: f64| {
                let mut bounds = [0.; 4];
                bounds[axis] = sign * (1. + distance / 8.);
                bounds[axis + 2] = bounds[axis];
                footprint(bounds, 16)
            };
            assert_eq!(point(2.), None);
            assert_eq!(point(1.), None);
            let r = point(0.5).unwrap();
            assert_eq!([r.x, r.y][axis], edge);
            assert_eq!([r.width, r.height][axis], 1);
        }
    }
    #[test]
    fn translated_mirrored_tree_covers_both_ends_and_obeys_screen_y() {
        let identity: Matrix =
            std::array::from_fn(|i| std::array::from_fn(|j| (i == j) as u8 as f32));
        let mut model = identity;
        model[0][0] = -2.;
        model[3][1] = 0.5;
        let mut bounds = [1., 1., -1., -1.];
        include(&mut bounds, identity, model, [-0.1; 4], [0.2; 4]).unwrap();
        let r = pixels(bounds, 1024).unwrap();
        let [left, bottom, right, top] = r.ndc(1024);
        assert!(left < -0.4 && right > 0.2 && bottom < 0.4 && top > 0.7 && r.y < 256);
        model[1][3] = 0.1;
        assert!(include(&mut bounds, identity, model, [-0.1; 4], [0.2; 4]).is_none());
        assert!(pixels([-1., -1., 1., 1.], 1024).is_none());
    }
}
