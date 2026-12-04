//! Skin/Morph实际72B结果先生成，再风；上一位置与上一风均来自同已提交参与者。
use super::*;
pub(super) fn check(c: &Arc<GpuContext>) {
    for morph in [false, true] {
        let (mut s, a) = if morph {
            super::super::morph_targets::fixture::scene(false, 0)
        } else {
            skin::scene(false)
        };
        for o in &mut s.objects {
            o.wind = Some(fixture::parameters());
        }
        let q = skin::requests(&s);
        let mut r = skin::renderer(c, &s, &a, SceneMsaaMode::Disabled, 0);
        let prefix = format!("e96-dynamic-morph{morph}");
        let first = fixture::draw(&mut r, c, &q, &format!("{prefix}-first"));
        oracle::motion(&first, 0., false);
        if morph {
            super::super::morph_targets::fixture::pose(&mut r, &a, 1, 1.);
        } else {
            skin::pose(&mut r, &a, 1, [0.125, 0.], false);
        }
        r.set_simulation_time_seconds(0.25).unwrap();
        let moved = fixture::draw(&mut r, c, &q, &format!("{prefix}-skin-plus-wind"));
        let mut dynamic = 0;
        let mut fixed = 0;
        for i in 0..(EXTENT[0] * EXTENT[1]) as usize {
            let id = moved.id(i);
            if id == 0 {
                assert_eq!(moved.motion(i), [0.; 4]);
                continue;
            }
            let delta = if moved.lookup[id as usize] == "animated" {
                dynamic += 1;
                0.375
            } else {
                fixed += 1;
                0.25
            };
            let expected = delta / 4.;
            let motion = moved.motion(i);
            oracle::quantized(motion[0], expected);
            assert_eq!(motion[1..], [0., 1., 1.]);
        }
        assert!(dynamic > 64 && fixed > 16);
        let pass = r
            .diagnostics()
            .cpu_pass_timings
            .iter()
            .find(|p| p.pass == ProductionPass::Skinning)
            .unwrap();
        assert!(pass.work.compute_dispatches > 0);
        let mut reference_scene = s.clone();
        for o in &mut reference_scene.objects {
            o.wind = None;
        }
        let mut reference_assets = a.clone();
        for m in &mut reference_assets.meshes {
            let dynamic = m.animation.is_some();
            m.animation = None;
            let vertices = m
                .vertices
                .iter()
                .map(|v| {
                    let mut v = *v;
                    v.position[0] += if dynamic { 0.375 } else { 0.25 };
                    if dynamic && morph {
                        v.normal = [1., 0., 0.];
                        v.tangent = [0., 1., 0., 1.];
                    }
                    v
                })
                .collect::<Vec<_>>();
            m.vertices = vertices.into();
        }
        let mut reference = skin::renderer(
            c,
            &reference_scene,
            &reference_assets,
            SceneMsaaMode::Disabled,
            0,
        );
        let mut rq = q.clone();
        rq[0].auxiliary_outputs.motion_vectors = false;
        let reference = fixture::draw(
            &mut reference,
            c,
            &rq,
            &format!("{prefix}-independent-reference"),
        );
        capture::equal_surface(&moved, &reference);
    }
    // 实际方向影仍用同Wind几何入口；不把CPU shader证明当影图性能/品质结论。
    let (mut scene, assets) = fixture::scene();
    for object in &mut scene.objects {
        object.cast_shadows = true;
    }
    let mut sun = crate::canvas_scene::CanvasSceneLight::new(
        "wind-sun",
        crate::canvas_scene::CanvasLightKind::Directional,
    );
    sun.direction = [0., 0., -1.];
    scene.lights = vec![sun];
    let q = fixture::requests(&scene, true);
    let mut r = skin::renderer(c, &scene, &assets, SceneMsaaMode::Disabled, 0);
    let _first = fixture::draw(&mut r, c, &q, "e96-directional-shadow-first");
    r.set_simulation_time_seconds(0.25).unwrap();
    let _next = fixture::draw(&mut r, c, &q, "e96-directional-shadow-quarter");
    let p = r
        .diagnostics()
        .cpu_pass_timings
        .iter()
        .find(|p| p.pass == ProductionPass::ShadowMap)
        .unwrap();
    assert!(p.work.indexed_draw_calls + p.work.indirect_indexed_draw_calls > 0);
    assert!(r.scene.pipelines.wind.as_ref().unwrap().shadow.is_some());
}
