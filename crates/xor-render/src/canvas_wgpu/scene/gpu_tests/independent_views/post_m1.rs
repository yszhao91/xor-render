//! Bloom/AA隔离与实际M1都消费同一相机；Game独立于编辑交互与全局线框。
use super::{fixture as f, *};
use crate::production::{BloomConfig, SpatialAaMode};
mod depth_observation;
mod game_policy;

#[test]
#[ignore = "真实GPU：独立Post64在AA两模式隔离，M1全部mip逐相机，Game不显示工具或选中"]
fn independent_views_post_isolation_m1_and_game_policy_match_actual_single_views() {
    let context = f::context(false);
    let (scene, assets) = input();
    let requests = f::views();
    for aa in [SpatialAaMode::Disabled, SpatialAaMode::Fxaa] {
        let label = if aa == SpatialAaMode::Disabled {
            "disabled"
        } else {
            "fxaa"
        };
        let config = ProductionRendererConfig {
            bloom: BloomConfig {
                enabled: true,
                threshold: 0.05,
                intensity: 0.7,
                ..Default::default()
            },
            ..f::config(false, true, aa)
        };
        let mut shared = f::renderer(&context, &scene, &assets, config);
        let actual = f::draw(&mut shared, &context, &requests);
        f::save(&format!("e50-post-{label}-four"), &shared, &actual);
        let post = shared.scene.post.test_uniform_owner();
        let params = f::words(&context, &post.0, &format!("e50-post-{label}-params"));
        for (slot, request) in requests.iter().enumerate() {
            let first = slot * post.2 as usize / 4;
            assert_eq!(params[first + 10], 1, "隔离位不能依赖AA模式");
            assert_eq!(params[first + 9], u32::from(aa != SpatialAaMode::Disabled));
            let expected = [
                request.rect.x as f32 + 0.5,
                request.rect.y as f32 + 0.5,
                (request.rect.x + request.rect.width) as f32 - 0.5,
                (request.rect.y + request.rect.height) as f32 - 0.5,
            ]
            .map(f32::to_bits);
            assert_eq!(&params[first + 12..first + 16], &expected);
            let mut single = f::renderer(&context, &scene, &assets, config);
            let reference = f::draw(&mut single, &context, std::slice::from_ref(request));
            f::equal_rect(
                &format!("e50-post-{label}-view{slot}"),
                &actual,
                &reference,
                request.rect,
            );
            // 深度与HZB数学不随AA变化；本合同只读一轮全部真实mip。
            if aa == SpatialAaMode::Disabled {
                depth_observation::compare(&shared, &single, &context, slot);
            }
        }
        game_policy::Input {
            context: &context,
            scene: &scene,
            assets: &assets,
            config,
            requests: &requests,
        }
        .verify(&mut shared, &actual, label);
    }
    // 实际0-storage设备选择Attributes144入口，仍执行同一独立矩阵与交互策略。
    let context = f::context(true);
    let mut scene = scene;
    scene.lights.clear();
    let config = ProductionRendererConfig {
        gpu_visibility: false,
        gpu_multi_draw: false,
        gpu_local_lights: false,
        gpu_local_light_depth: false,
        ..f::config(false, false, SpatialAaMode::Disabled)
    };
    let mut shared = f::renderer(&context, &scene, &assets, config);
    let actual = f::draw(&mut shared, &context, &requests);
    for (slot, request) in requests.iter().enumerate() {
        let mut single = f::renderer(&context, &scene, &assets, config);
        let reference = f::draw(&mut single, &context, std::slice::from_ref(request));
        f::equal_rect(
            &format!("e50-attributes-view{slot}"),
            &actual,
            &reference,
            request.rect,
        );
    }
    game_policy::Input {
        context: &context,
        scene: &scene,
        assets: &assets,
        config,
        requests: &requests,
    }
    .verify(&mut shared, &actual, "attributes");
}

fn input() -> (CanvasSceneSnapshot, RenderAssetSnapshot) {
    let (mut scene, assets) = f::data();
    // 大面积高亮覆盖边界，邻接视图两像素间隙小于Bloom核，防止空背景假通过。
    let mut selected = scene
        .objects
        .iter()
        .find(|o| o.id == "selected")
        .unwrap()
        .clone();
    selected.position = [0.0; 3];
    selected.scale = [12.0, 9.0, 0.4];
    selected.layers = crate::canvas_scene::CanvasLayerMask::ALL;
    selected.material.inline_surface.base_color = [0.9, 0.2, 0.05, 1.0];
    let mut back = selected.clone();
    back.id = "back".into();
    back.selected = false;
    back.position[2] = 1.0;
    back.scale = [6.0, 4.0, 0.4];
    back.material.inline_surface.base_color = [0.05, 0.2, 0.9, 1.0];
    scene.objects = vec![selected, back];
    (scene, assets)
}
