//! 原Material64实际FS读取；Storage slot取原GPU ObjectRef，Attributes取原Uniform。
use super::{fixture as f, *};
fn expected(slot: u32) -> [u32; 16] {
    let values: [f32; 16] = if slot == 2 {
        [
            1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, -1.0,
        ]
    } else {
        [
            0.8,
            0.6,
            0.4,
            1.0,
            0.05,
            0.1,
            0.15,
            1.0,
            0.2,
            if slot == 0 { 0.0 } else { 0.5 },
            if slot == 0 { 0.35 } else { 0.8 },
            if slot == 0 { -2.0 } else { 0.0 },
            0.0,
            1.0,
            1.0,
            0.45,
        ]
    };
    values.map(f32::to_bits)
}
pub(super) fn verify(renderer: &WgpuCanvasRenderer, context: &Arc<GpuContext>, label: &str) {
    let s = &renderer.scene;
    let references = s.instance_buffers.storage_buffers().map(|buffers| {
        super::super::data_layers::fixture::words(
            context,
            buffers[2],
            &format!("{label}-object-refs"),
        )
    });
    let mut seen = [false; 3];
    let mut facts = Vec::new();
    for (bin, batch) in s.mesh.batches.iter().enumerate() {
        let author_slot = (0..3)
            .find(|&i| golden::material(i).key == batch.material.key)
            .unwrap();
        if seen[author_slot as usize] {
            continue;
        }
        seen[author_slot as usize] = true;
        let actual_slot = references
            .as_ref()
            .map_or(0, |words| words[batch.instances.start as usize * 4 + 3]);
        let source = format!(
            "\n@fragment fn e56_material(@builtin(position) p:vec4<f32>)->@location(0) vec4<u32>{{\nlet m=load_material_slot({actual_slot}u);switch u32(p.x) {{case 0u:{{return bitcast<vec4<u32>>(m.base_color);}}case 1u:{{return bitcast<vec4<u32>>(m.emissive);}}case 2u:{{return bitcast<vec4<u32>>(m.pbr);}}default:{{return bitcast<vec4<u32>>(m.flags);}}}}\n}}"
        );
        let pipeline = probe::pipeline(renderer, context, source, "e56_material");
        let group = s
            .materials
            .as_ref()
            .unwrap()
            .bind_group(&batch.material_key);
        let actual = probe::read(
            renderer,
            context,
            &pipeline,
            group,
            [4, 1],
            &format!("{label}-bin{bin}-material64-raw"),
        );
        assert_eq!(actual.as_slice(), expected(author_slot).as_slice());
        facts.push(serde_json::json!({"bin":bin,"author_slot":author_slot,"actual_gpu_slot":actual_slot,"actual_material_words":actual,"independent_expected_words":expected(author_slot)}));
    }
    assert_eq!(seen, [true; 3]);
    f::json(
        &format!("{label}-material64"),
        serde_json::json!({"facts":facts,"actual_storage":s.pipelines.storage_instances,
        "layout":"base/emissive/pbr/flags; pbr.z AO at40, pbr.w signed normalScale at44; original64B",
        "source":"original production BG; actual ObjectRef GPU slot or original Attribute uniform; no COPY_SRC usage added"}),
    );
}
