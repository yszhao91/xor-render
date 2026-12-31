//! 透明面不积水，但接收地面返照。远处光学体不能改变雨棚下的局部光照。
use super::*;

#[test]
#[ignore = "真实 GPU：透明受光面只按局地雨棚改变地面返照"]
fn blend_ground_bounce_is_independent_of_distant_sky_volume() {
    let gpu = super::super::super::scene_msaa::fixture::context();
    let (mut scene, assets) = floor_scene();
    let surface = &mut scene.objects[0].material.inline_surface;
    surface.alpha_mode = crate::production::RenderAlphaMode::Blend;
    surface.base_color[3] = 0.6;
    surface.emissive_strength = 0.;
    scene.environment.atmosphere.as_mut().unwrap().wetness = 1.;
    let roof = half_shelter(true, 1.);
    let mut volumes = roof.volumes().to_vec();
    let mut far = half_shelter(false, 0.4).volumes()[0].clone();
    far.center_m[0] = 100.;
    volumes.push(far);
    let both = Arc::new(CanvasWeatherShelter::new(volumes, vec![]).unwrap());
    let mut r = fixture::renderer(&gpu, 0, SceneMsaaMode::Disabled, 64, &scene, &assets);
    let mut frame = |name: &str, shelter| {
        scene.environment.weather_shelter = shelter;
        r.set_scene(&scene);
        fixture::draw(&mut r, &gpu, &scene, name).hdr
    };
    let open = frame("blend-open", None);
    let covered = frame("blend-roof", Some(roof));
    let distant = frame("blend-distant", Some(both));
    // 每像素 RGBA16F。左半面有雨棚，右半面留作无遮蔽对照。
    let differences = |a: &[u8], b: &[u8]| {
        assert_eq!((a.len(), b.len()), (64 * 32 * 8, 64 * 32 * 8));
        let mut count = [0; 2];
        for (i, (x, y)) in a.chunks_exact(8).zip(b.chunks_exact(8)).enumerate() {
            count[i % 64 / 32] += usize::from(x != y);
        }
        count
    };
    let local = differences(&open, &covered);
    let remote = differences(&covered, &distant);
    println!("透明返照变化像素 左右半幅 局地 {local:?} 远处 {remote:?}");
    assert_eq!(remote, [0, 0]);
    assert!(local[0] > 20 && local[1] == 0, "{local:?}");
}
