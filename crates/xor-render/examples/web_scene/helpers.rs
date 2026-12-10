//! 示例仅装配Renderer公共辅助物；不复制通用几何算法。
use xor_render::canvas_scene::{CanvasGridHelper, CanvasSceneSnapshot, canvas_axes_helper};

pub(super) fn append(scene: &mut CanvasSceneSnapshot, enabled: [bool; 2]) -> Result<(), String> {
    if !enabled.iter().any(|value| *value) {
        return Ok(());
    }
    // 展示地面来自实际模型最低点；lab地面是Y=0m，不能给两个场景硬套同一高度。
    let ground = scene
        .objects
        .iter()
        .find(|o| o.id == "showcase-floor" || o.id == "generated-floor")
        .map(|object| object.position[1])
        // 实例场景的源方块边长1m，中心Y=0.5m；底面为实际Y=0m，无额外接影网格。
        .or_else(|| {
            scene
                .objects
                .iter()
                .find(|o| o.id == "instance-0-0")
                .map(|object| object.position[1] - 0.5)
        })
        .ok_or("辅助物需要当前场景的实际地面或实例底面")?;
    // 辅助条宽0.008m，中心抬高0.006m，避免与地面共面；场景以2m展示物为尺度。
    let origin_m = [0., ground + 0.006, 0.];
    if enabled[0] {
        scene.objects.extend(
            CanvasGridHelper {
                origin_m,
                half_cells: 5,
                spacing_m: 0.5,
                line_width_m: 0.008,
                max_segments: 22,
            }
            .objects("public-demo")
            .map_err(|e| format!("网格辅助物：{e:?}"))?,
        );
    }
    if enabled[1] {
        scene.objects.extend(
            canvas_axes_helper("public-demo", origin_m, 1., 0.012)
                .map_err(|e| format!("坐标轴辅助物：{e:?}"))?,
        );
    }
    Ok(())
}
