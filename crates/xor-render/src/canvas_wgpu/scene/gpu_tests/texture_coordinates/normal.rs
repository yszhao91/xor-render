//! 法线物理框架由独立f64方程核对；实际作者Reset/COW/取消沿生产入口。
use super::*;
#[test]
#[ignore = "实际GPU：normal UV1→UV0、旋转镜像/小大scale/退化、COW旧命令与退款"]
fn production_normal_coordinates_preserve_basis_switch_and_binding_lifetimes() {
    let context = super::super::scene_msaa::fixture::context();
    let (mut scene, mut assets) = data::data();
    data::only_slot(&mut scene, 1);
    // 倾斜实际方向灯使UV1→UV0法线变化有明确主图消费者，不靠对称视角偶然差异。
    scene.lights[0].direction = [-0.5, -0.2, -1.0];
    assets.meshes[0].submeshes[0].tangent_tex_coord = 1;
    let vertices = assets.meshes[0]
        .vertices
        .iter()
        .map(|v| RenderMeshVertex {
            tangent: [-1., 0., 0., -1.],
            ..*v
        })
        .collect::<Vec<_>>();
    assets.meshes[0].vertices = vertices.into();
    let cases = [
        xor_asset::TextureUvTransform {
            tex_coord: 1,
            ..Default::default()
        },
        xor_asset::TextureUvTransform::default(),
        xor_asset::TextureUvTransform {
            tex_coord: 1,
            scale: [-1., 2.],
            ..Default::default()
        },
        xor_asset::TextureUvTransform {
            rotation: std::f32::consts::FRAC_PI_2,
            ..Default::default()
        },
        xor_asset::TextureUvTransform {
            scale: [1e-30, 2e-30],
            ..Default::default()
        },
        xor_asset::TextureUvTransform {
            scale: [1e30, 2e30],
            ..Default::default()
        },
        xor_asset::TextureUvTransform {
            scale: [0., 1.],
            ..Default::default()
        },
    ];
    for (i, uv) in cases.into_iter().enumerate() {
        scene.objects[0].material.inline_textures.coordinates.normal = Some(uv);
        let mut renderer = data::renderer(&context, &scene, &assets);
        let frame = f::draw(&mut renderer, &context, &scene);
        let label = format!("e64-normal-frame-{i}");
        f::save(&label, &frame);
        let values = super::super::tangent_probe_support::normals(
            &renderer,
            context.device(),
            context.queue(),
        );
        let raw = values
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>();
        super::super::image::save(&label, "rgba32f", &raw);
        let expected = direction(uv);
        let mut covered = 0;
        for value in &values {
            if value[3] == 0. {
                continue;
            }
            covered += 1;
            for axis in 0..3 {
                assert!(
                    (f64::from(value[axis]) - expected[axis]).abs() < 3e-6,
                    "{label} axis{axis}: {value:?} expected{expected:?}"
                );
            }
        }
        assert!(covered > 100, "方向probe必须有真实表面");
    }
    scene.objects[0].material.inline_textures.coordinates.normal = Some(cases[0]);
    let mut actual = data::renderer(&context, &scene, &assets);
    let before = f::draw(&mut actual, &context, &scene);
    let budgets = [
        actual.scene.resident_texture_budget.clone(),
        actual.scene.instance_buffers.resource_budget().clone(),
        actual.scene.geometry_pages.budget().clone(),
        actual.scene.target_budget.clone(),
    ];
    let old = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_bindings_with_resources();
    let old_texture = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_asset_texture_with_resource("slot1");
    let pending_old = f::encode(&mut actual, &context, &scene, true).unwrap();
    // 原basis=UV1，实例显式default重置到UV0必须真正重建frame，不沿旧T。
    scene.objects[0].material.inline_textures.coordinates.normal = Some(Default::default());
    actual.set_scene(&scene);
    let pending_new = f::encode(&mut actual, &context, &scene, true).unwrap();
    f::equal("e64-uv-old-encoded", &pending_old.submit(&context), &before);
    let changed = pending_new.submit(&context);
    let mut reference = data::renderer(&context, &scene, &assets);
    let expected = f::draw(&mut reference, &context, &scene);
    f::equal("e64-uv-reset-current", &changed, &expected);
    assert_ne!(
        before.hdr, changed.hdr,
        "实际basis切换必须改变偏向法线的照明"
    );
    let cache = actual.scene.materials.as_ref().unwrap();
    let next_texture = cache.test_asset_texture_with_resource("slot1");
    assert_eq!(old_texture.0, next_texture.0);
    assert!(old_texture.1.same_allocation(&next_texture.1));
    assert_ne!(
        old[0].0,
        cache.test_bindings_with_resources()[0].0,
        "只换UV参数有新不可变BG"
    );
    let retained = cache.test_sampling_owners();
    assert_eq!(retained[0].0.size(), 288);
    scene.objects[0].material.inline_textures.coordinates.normal = Some(cases[2]);
    actual.set_scene(&scene);
    let cancelled = f::encode(&mut actual, &context, &scene, true).unwrap();
    drop(cancelled);
    let recovered = f::draw(&mut actual, &context, &scene);
    let mut reference2 = data::renderer(&context, &scene, &assets);
    let expected = f::draw(&mut reference2, &context, &scene);
    f::equal("e64-uv-cancel-recovery", &recovered, &expected);
    // 缺集合不是零占位/回退：失败保留当前参数、材质和全部额度。
    let used = budgets.each_ref().map(|b| b.used_bytes());
    let old_groups = actual
        .scene
        .materials
        .as_ref()
        .unwrap()
        .test_bindings_with_resources();
    let mut invalid = assets.clone();
    invalid.meshes[0].uv1 = None;
    invalid.meshes[0].submeshes[0].uv1_available = false;
    invalid.meshes[0].submeshes[0].tangent_tex_coord = 0;
    actual.set_assets(&invalid);
    assert!(f::encode(&mut actual, &context, &scene, true).is_err());
    assert_eq!(used, budgets.each_ref().map(|b| b.used_bytes()));
    assert_eq!(
        old_groups[0].0,
        actual
            .scene
            .materials
            .as_ref()
            .unwrap()
            .test_bindings_with_resources()[0]
            .0
    );
    drop(old_groups);
    drop(reference2);
    drop(reference);
    drop(actual);
    drop(retained);
    drop(next_texture);
    drop(old_texture);
    assert!(
        budgets[0].used_bytes() > 0 && budgets[1].used_bytes() > 0,
        "旧BG观察者配票据保持收费"
    );
    drop(old);
    for budget in budgets {
        assert_eq!(budget.used_bytes(), 0, "最后真实owner释放退款");
    }
}
/// 作者三角的dP/dUV0=[[2,1],[0,2]]，UV1=(1-u,v)，不能把图面XY当正交UV。
/// 用该作者Jacobian乘逆R×S，再正交化；不调用生产transform/frame代码。
fn direction(uv: xor_asset::TextureUvTransform) -> [f64; 3] {
    if uv.scale.contains(&0.) {
        return [0., 0., 1.];
    }
    let (s, c) = f64::from(uv.rotation).sin_cos();
    let [sx, sy] = uv.scale.map(f64::from);
    let source_sign = if uv.tex_coord == 1 { -1. } else { 1. };
    // P角点=(-.75,-.75),(.75,-.75),(0,.75)，UV0角点见data.rs：
    // dP/du=(2,0)，dP/dv=(1,2)。常数来自手写作者输入，不从GPU结果拟合。
    let t = unit([2. * source_sign * c / sx - s / sy, -2. * s / sy, 0.]);
    let raw_b = [2. * source_sign * s / sx + c / sy, 2. * c / sy, 0.];
    let handed = if -t[1] * raw_b[0] + t[0] * raw_b[1] < 0. {
        -1.
    } else {
        1.
    };
    let b = [-t[1] * handed, t[0] * handed, 0.];
    let mapped = unit([
        180. / 255. * 2. - 1.,
        150. / 255. * 2. - 1.,
        240. / 255. * 2. - 1.,
    ]);
    unit([
        t[0] * mapped[0] + b[0] * mapped[1],
        t[1] * mapped[0] + b[1] * mapped[1],
        mapped[2],
    ])
}
fn unit(v: [f64; 3]) -> [f64; 3] {
    let scale = v.into_iter().map(f64::abs).fold(0., f64::max);
    let v = v.map(|x| x / scale);
    let len = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    v.map(|x| x / len)
}
