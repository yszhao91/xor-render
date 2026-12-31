//! 原owner活着时回读实际整数表、GPU Args和M1全部mip。
use super::{fixture as f, *};
use crate::canvas_wgpu::scene::gpu_tests::instance_storage::{
    metadata_offset, META_WORDS, REF_WORDS,
};

pub(super) fn payload(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    scene: &CanvasSceneSnapshot,
    label: &str,
    attributes: bool,
) {
    let mesh = &renderer.scene.mesh;
    let buffers = &renderer.scene.instance_buffers;
    if attributes {
        let raw = f::attribute_words(renderer, context, &format!("{label}-attributes144"));
        for (draw, id) in mesh.instance_objects.iter().enumerate() {
            let object = scene
                .objects
                .iter()
                .find(|object| Some(&object.id) == id.as_ref())
                .unwrap();
            assert_eq!(
                &raw[draw * 36 + 32..draw * 36 + 36],
                &[object.layers.bits(), object.lighting_layers.bits(), 0, 0],
                "actual144字节两整数不能截位"
            );
        }
    } else {
        let tables = buffers.storage_buffers().unwrap();
        let refs = f::words(context, tables[2], &format!("{label}-refs16"));
        let metadata = f::words(context, tables[3], &format!("{label}-metadata48"));
        for (draw, id) in mesh.instance_objects.iter().enumerate() {
            let object = scene
                .objects
                .iter()
                .find(|object| Some(&object.id) == id.as_ref())
                .unwrap();
            let first = metadata_offset(&refs, draw);
            assert_eq!(
                &metadata[first + 4..first + 8],
                &[object.layers.bits(), object.lighting_layers.bits(), 0, 0]
            );
            assert_eq!(metadata[first], refs[draw * REF_WORDS + 1]);
            assert_eq!(metadata[first + 2], refs[draw * REF_WORDS + 2]);
            assert_eq!(metadata[first + 1], 1);
            assert_eq!(
                &metadata[first + 8..first + META_WORDS],
                &crate::canvas_wgpu::scene::alpha_coverage::stable_seed(&object.id)
            );
        }
    }
}
pub(super) fn m1(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> Vec<Vec<u32>> {
    let mut all = Vec::new();
    for view in renderer.scene.occlusion.test_views() {
        let mut textures = vec![(&view.depth.0, 0, view.extent)];
        textures.extend(
            view.mips
                .iter()
                .enumerate()
                .map(|(mip, &extent)| (&view.hzb.0, mip as u32, extent)),
        );
        for (index, (texture, mip, extent)) in textures.into_iter().enumerate() {
            let words = super::super::occlusion_producer::readback::texture(
                context.device(),
                context.queue(),
                texture,
                mip,
                extent,
            );
            assert!(words.iter().all(|&word| f32::from_bits(word).is_finite()));
            if index == 0 {
                assert!(
                    words.iter().any(|&word| {
                        let value = f32::from_bits(word);
                        value > 0.0 && value <= 1.0
                    }),
                    "真实M1可见几何"
                );
            }
            super::super::image::save(
                &format!("{label}-slot{}-texture{index}-mip{mip}", view.slot),
                "u32le",
                bytemuck::cast_slice(&words),
            );
            all.push(words);
        }
    }
    assert!(!all.is_empty(), "实际M1路径须执行");
    all
}
pub(super) fn base_args(
    renderer: &WgpuCanvasRenderer,
    context: &Arc<GpuContext>,
    label: &str,
) -> Vec<u32> {
    let visibility = renderer.scene.visibility.as_ref().unwrap();
    f::words(context, visibility.test_outputs().0, label)
}
