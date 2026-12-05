//! 独立实际CPU顶点烘焙+绕序输入与同Scene主图参考；不建立通用投影误差常数。
use super::*;
use crate::canvas_wgpu::uploads::FrameUploadPool;

fn run(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    snapshot: &CanvasSceneSnapshot,
    assets: &RenderAssetSnapshot,
    name: &str,
) -> capture::Capture {
    let extent = [64, 64];
    let views = fixture::views(extent);
    let renderer = preparation::prepare(
        device,
        queue,
        snapshot,
        assets,
        extent,
        &views,
        CanvasGizmoMode::Hidden,
    );
    let mut state = encoding::producer(device, &renderer, extent, &views);
    let mut pool = FrameUploadPool::new(device, 65536, 16);
    let encoded = encoding::record(
        device, &renderer, &mut state, &mut pool, extent, &views, true,
    );
    let result = capture::capture(device, queue, &renderer, &state, encoded, extent);
    evidence::save(
        name,
        device,
        &renderer,
        snapshot,
        &views,
        &result,
        &BTreeSet::new(),
        "perspective/near actual raster reference; CPU baked positions/winding are independent physical input, not conservative query proof",
    );
    // 配对的另一套实际输入尚未捕获，数值/集合比较由调用者最后统一执行。
    result
}

#[test]
#[ignore = "真实GPU：透视/近面与四mirror/doubleSide真实PSO，CPU独立烘焙几何depth逐bits对照"]
fn perspective_mirrored_nonuniform_double_sided_and_near_crossing_match_baked_geometry() {
    let (device, queue) = device(false);
    for (index, (scale, back)) in [
        ([0.5, 1.0, 0.5], false),
        ([-0.5, 1.0, 0.5], false),
        ([-0.5, 1.0, 0.5], true),
        ([0.5, 1.0, 0.5], true),
        ([0.5, 1.0, 0.5], true),
    ]
    .into_iter()
    .enumerate()
    {
        let (mut snapshot, assets) = super::super::tangent_probe::fixture(scale, back, true, -1.0);
        let (mut baked, baked_assets) = super::super::mirrored_reference::baked(scale, back);
        let mut camera = snapshot.camera.unwrap();
        camera.projection = CanvasProjection::Perspective {
            vertical_fov_degrees: 55.0,
            near: 0.1,
            far: 10.0,
        };
        if index == 4 {
            camera.position = [0.0, 0.0, 0.35];
            snapshot.objects[0].rotation_degrees = [0.0, 60.0, 0.0];
            baked.objects[0].rotation_degrees = snapshot.objects[0].rotation_degrees;
        }
        snapshot.camera = Some(camera);
        baked.camera = Some(camera);
        let actual = run(
            &device,
            &queue,
            &snapshot,
            &assets,
            &format!("geometry-{index}-instanced"),
        );
        let reference = run(
            &device,
            &queue,
            &baked,
            &baked_assets,
            &format!("geometry-{index}-baked"),
        );
        // 两份原件已写盘；同源主图对照和独立烘焙对照分别陈述，不混为M0证明。
        let views = fixture::views([64, 64]);
        oracle::views(&actual, &views, true);
        oracle::views(&reference, &views, true);
        assert_eq!(
            actual.views[0].depth, reference.views[0].depth,
            "case{index} CPU baked vs actual model"
        );
        let covered = actual.views[0]
            .depth
            .iter()
            .filter(|&&v| f32::from_bits(v) > 0.0)
            .count();
        assert!(
            covered > 0,
            "case{index}必须实际产生片元，不能以双空附件假通过"
        );
        assert!(actual.views[0]
            .depth
            .iter()
            .all(|&v| f32::from_bits(v).is_finite()));
        assert_eq!(actual.catalog.as_ref().unwrap()[3][1], 1);
        assert_eq!(reference.catalog.as_ref().unwrap()[3][1], 1);
    }
}
