//! 活动场景重新收集遮蔽体时，静态表与几何都相同才能沿用原设备缓冲。
use super::*;

#[test]
#[ignore = "真实 GPU：重建雨棚、移动雨棚和重烘天空的资源寿命与画面"]
fn shared_transfer_reuses_only_unchanged_projected_shelters() {
    let gpu = super::super::super::scene_msaa::fixture::context();
    let (mut scene, assets) = floor_scene();
    scene.objects[0].material.inline_surface.emissive_strength = 0.;
    scene.environment.atmosphere.as_mut().unwrap().wetness = 1.;
    let grid = |red| {
        Arc::new(
            CanvasDiffuseTransfer::new(
                [-20.; 3],
                [10.; 3],
                [4; 3],
                vec![Some([red, 0.2, 0.1, 0.7]); 64],
            )
            .unwrap(),
        )
    };
    let mut r = fixture::renderer(&gpu, 0, SceneMsaaMode::Disabled, 64, &scene, &assets);
    let mut project = |name: &str, table, x| {
        let mut volumes = half_shelter(true, 1.).volumes().to_vec();
        volumes[0].center_m[0] = x;
        let shelter = CanvasWeatherShelter::new(volumes, vec![]).unwrap();
        scene.environment.weather_shelter =
            Some(Arc::new(shelter.with_diffuse_transfer(Some(table))));
        r.set_scene(&scene);
        let hdr = fixture::draw(&mut r, &gpu, &scene, name).hdr;
        let installed = r.scene.pipelines.shelter.as_ref().unwrap();
        (installed.lease.id(), hdr)
    };
    let table = grid(0.1);
    let a = project("shelter-initial", table.clone(), -5.);
    let b = project("shelter-reproject", table.clone(), -5.);
    let c = project("shelter-shift", table, 5.);
    let d = project("shelter-rebake", grid(0.85), 5.);
    assert_eq!(a.0, b.0);
    assert!(a.1 == b.1);
    assert_ne!(b.0, c.0);
    assert!(b.1 != c.1);
    assert_ne!(c.0, d.0);
    assert!(c.1 != d.1);
}
