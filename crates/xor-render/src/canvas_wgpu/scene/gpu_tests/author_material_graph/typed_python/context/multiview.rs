//! 两个真实相机/裁剪矩形不共享错误的view0常量；片元位置必须含物理origin和半像素。
use super::*;

const SOURCE: &str = r#"
def material():
    eye = camera_position()
    forward = camera_forward()
    origin = viewport_origin()
    size = viewport_size()
    red = 0.5 + eye.x * 0.25
    if is_orthographic():
        red += 0.25
    blue = 0.125 + origin.x / size.x * 0.125 + origin.y / size.y * 0.25
    pixel = fragment_position()
    phase = (int(pixel.x) + int(pixel.y) * 2) % 4
    r = 0.125 + float(phase) * 0.125 + fract(pixel.x) * 0.125 + fract(pixel.y) * 0.0625 + time_seconds() * 0.125
    return surface(emissive=vec3(red, 0.25 - forward.z * 0.25, blue), roughness=r)
"#;

fn requests() -> Vec<RenderCanvasRequest> {
    [
        (
            RenderCanvasProfile::Scene3D,
            PhysicalCanvasRect::new(3, 4, 16, 16),
            [0.0, 0.0, 3.0],
            1,
            true,
        ),
        (
            RenderCanvasProfile::Game,
            PhysicalCanvasRect::new(35, 11, 16, 8),
            [3.0, 0.0, 0.0],
            2,
            false,
        ),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (profile, rect, position, layer, ortho))| {
        let camera = CanvasSceneCamera {
            position,
            target: Some([0.0; 3]),
            up: Some([0.0, 1.0, 0.0]),
            rotation_degrees: [0.0; 3],
            projection: if ortho {
                CanvasProjection::Orthographic {
                    vertical_size: 2.8,
                    near: 0.1,
                    far: 10.0,
                }
            } else {
                CanvasProjection::Perspective {
                    vertical_fov_degrees: 60.0,
                    near: 0.1,
                    far: 10.0,
                }
            },
            cull_mask: CanvasLayerMask::from_bits(layer),
        };
        RenderCanvasRequest {
            id: format!("context-view-{index}"),
            rect,
            profile,
            clear_color: [0.0, 0.0, 0.0, 1.0],
            auxiliary_outputs: OUTPUTS,
            view_camera: Some(RenderViewCamera {
                camera,
                cut_revision: 0,
                visibility_distance: Default::default(),
            }),
        }
    })
    .collect()
}

fn verify(actual: &capture::Capture, reference: &capture::Capture) -> serde_json::Value {
    assert_eq!(actual.rgba, reference.rgba);
    assert_eq!(
        actual.hdr, reference.hdr,
        "真实camera/forward/orthographic/viewport值须符合独立常量参考"
    );
    assert_eq!(actual.raw[0], reference.raw[0]);
    assert_eq!(actual.raw[2], reference.raw[2]);
    assert_eq!(actual.lookup, reference.lookup);
    // 宿主t=.25；像素中心(x+.5,y+.5)带来的两项为.0625+.03125，故r=.25+phase*.125。
    let expected = [0x3400u16, 0x3600, 0x3800, 0x3900];
    let rectangles = [(3, 4, 16, 16), (35, 11, 16, 8)];
    let ids: [u32; 2] = std::array::from_fn(|view| {
        let name = format!("context-object-{view}");
        actual.lookup.iter().position(|id| *id == name).unwrap() as u32
    });
    let mut phases = [[false; 4]; 2];
    let mut visible = [0; 2];
    for index in 0..64 * 32 {
        let x = index % 64;
        let y = index / 64;
        let view = rectangles.iter().position(|&(left, top, width, height)| {
            x >= left && x < left + width && y >= top && y < top + height
        });
        let id = actual.id(index);
        let Some(view) = view else {
            assert_eq!(id, 0, "非零对象身份不得越过两个真实viewport");
            assert_eq!(
                &actual.rgba[index * 4..index * 4 + 3],
                &[0; 3],
                "viewport外不得串入材质颜色"
            );
            continue;
        };
        if id == 0 {
            continue;
        }
        assert_eq!(id, ids[view], "每个viewport只能看见对应layer对象");
        visible[view] += 1;
        let a = &actual.raw[1][index * 8..index * 8 + 8];
        let b = &reference.raw[1][index * 8..index * 8 + 8];
        assert_eq!(&a[..6], &b[..6], "输入上下文不得改变几何法线");
        let phase = (x + y * 2) % 4;
        phases[view][phase] = true;
        assert_eq!(
            u16::from_le_bytes(a[6..8].try_into().unwrap()),
            expected[phase],
            "fragment_position必须是实际Canvas绝对像素中心：pixel={index}"
        );
    }
    for view in 0..2 {
        assert!(visible[view] > 0, "view{view}必须有实际非零对象像素");
        assert!(
            phases[view].into_iter().all(|value| value),
            "view{view}独立覆盖四种片元位置相位"
        );
    }
    support::visible(actual, 2);
    serde_json::json!({"rectangles":rectangles,"object_ids":ids,"visible_pixels":visible,"phases":phases})
}

#[test]
#[ignore = "实际GPU：ABI2多view相机/viewport/片元位置及Scene/Game、Storage/Attributes独立oracle"]
fn typed_python_gpu_context_multiview_reads_real_camera_and_physical_fragment_inputs() {
    for attributes in [false, true] {
        let context = base::context(attributes);
        let (mut actual, mut reference, assets) = sources(SOURCE, "context-multiview");
        actual.objects.push(actual.objects[0].clone());
        reference.objects.push(reference.objects[0].clone());
        for (index, (a, b)) in actual
            .objects
            .iter_mut()
            .zip(&mut reference.objects)
            .enumerate()
        {
            a.id = format!("context-object-{index}");
            a.layers = CanvasLayerMask::from_bits(1 << index);
            a.scale = [0.65; 3];
            a.rotation_degrees = [0.0, if index == 0 { 0.0 } else { 90.0 }, 0.0];
            b.id = a.id.clone();
            b.layers = a.layers;
            b.scale = a.scale;
            b.rotation_degrees = a.rotation_degrees;
            b.material.inline_surface.emissive_color = if index == 0 {
                [0.75, 0.5, 0.2109375]
            } else {
                [1.25, 0.25, 0.7421875]
            };
            b.material.inline_surface.roughness = 0.25;
        }
        let views = requests();
        let mut renderer =
            fixture::renderer(&context, 0, SceneMsaaMode::Disabled, 96, &actual, &assets);
        renderer.set_simulation_time_seconds(0.25).unwrap();
        let label = format!("typed-python-context-multiview-attributes{attributes}");
        let observed = capture::submit(
            capture::encode(&mut renderer, &context, &views).unwrap(),
            &context,
            &format!("{label}-actual"),
        );
        let mut builtin = fixture::renderer(
            &context,
            0,
            SceneMsaaMode::Disabled,
            96,
            &reference,
            &assets,
        );
        let expected = capture::submit(
            capture::encode(&mut builtin, &context, &views).unwrap(),
            &context,
            &format!("{label}-builtin"),
        );
        let per_view = verify(&observed, &expected);
        fact(
            &format!("{label}-facts"),
            serde_json::json!({"attributes":attributes,"time_seconds":0.25,"views":[[3,4,16,16],[35,11,16,8]],"per_view":per_view,"diagnostics":renderer.diagnostics()}),
        );
    }
}
