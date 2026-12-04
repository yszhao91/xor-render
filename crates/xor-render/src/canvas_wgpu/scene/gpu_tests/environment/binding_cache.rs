//! 独立候选A/B：正式Canvas同Device同输入全纹理对照，不改变原oracle/CostFail。
use super::*;
use crate::canvas_wgpu::scene::environment::CookBindingSnapshot;

mod scalar;
mod support;

#[test]
#[ignore = "真实GPU：E42默认/最大源冷态及ReadyDFG复用，局部绑定共享全输出逐bit同原路径"]
fn scratch_local_bindings_keep_all_derived_texels_and_reuse_quality() {
    let (device, queue) = device(false);
    for width in [1024, 4096] {
        let a = fixtures::analytic(
            width,
            fixtures::Field::Gaussian {
                direction: [0.0, 0.0, 1.0],
                sigma: 0.05,
            },
            1,
        );
        let b = fixtures::analytic(width, fixtures::Field::Direction, 2);
        let mut reference = support::renderer(&device, &a, false);
        let mut candidate = support::renderer(&device, &a, true);
        support::compare(
            &mut reference,
            &mut candidate,
            &device,
            &queue,
            width,
            true,
            &format!("e42-w{width}-cold"),
        );
        let (scene, assets) = fixtures::scene(&b);
        for renderer in [&mut reference, &mut candidate] {
            renderer.set_assets(&assets);
            renderer.set_scene(&scene);
        }
        support::compare(
            &mut reference,
            &mut candidate,
            &device,
            &queue,
            width,
            false,
            &format!("e42-w{width}-reuse-dfg"),
        );
    }
}

#[test]
#[ignore = "真实GPU：E42参数COW与稳定/NoRender沿用版本固定模式，不新增Cook/绑定"]
fn scalar_cow_and_no_render_keep_fixed_binding_mode_without_new_cook() {
    scalar::verify();
}
