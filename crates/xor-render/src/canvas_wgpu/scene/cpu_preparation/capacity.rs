//! 输入目录收费不重复收费共享模型/像素Arc；逻辑/物理页和owned字符串独立计入。
use crate::{
    canvas_scene::CanvasSceneSnapshot, canvas_wgpu::CanvasRenderError,
    production::RenderAssetSnapshot,
};
fn add(total: &mut u64, n: u64) -> Result<(), CanvasRenderError> {
    *total = total
        .checked_add(n)
        .ok_or(CanvasRenderError::SceneCpuPreparationInvalid {
            reason: "SceneCPU目录容量溢出",
        })?;
    Ok(())
}
pub(super) fn input_bytes<C>(
    scene: &CanvasSceneSnapshot<C>,
    assets: &RenderAssetSnapshot,
) -> Result<u64, CanvasRenderError> {
    let mut n = (std::mem::size_of_val(scene) + std::mem::size_of_val(assets)) as u64;
    macro_rules! rows {
        ($v:expr) => {
            add(&mut n, std::mem::size_of_val($v.as_slice()) as u64)?
        };
    }
    add(
        &mut n,
        scene
            .environment
            .post_process_material
            .as_ref()
            .map_or(0, |s| s.len()) as u64,
    )?;
    rows!(scene.objects);
    rows!(scene.lights);
    rows!(scene.terrain_bindings);
    rows!(scene.particle_emitters);
    rows!(scene.hlod_groups);
    rows!(scene.reflection_probes);
    rows!(assets.meshes);
    rows!(assets.textures);
    rows!(assets.normal_statistics);
    rows!(assets.environments);
    rows!(assets.lightmaps);
    rows!(assets.terrain_grids);
    rows!(assets.terrain_controls);
    rows!(assets.mesh_lods);
    rows!(assets.materials);
    rows!(assets.material_instances);
    // 目录映射/实例兼容计划scratch的有限上界，先联合预留再创建；共享载荷不复制。
    add(
        &mut n,
        (scene.objects.len() as u64) * 1024 + (assets.meshes.len() as u64) * 1024,
    )?;
    for o in &scene.objects {
        add(
            &mut n,
            o.id.len() as u64
                + o.mesh_asset.as_ref().map_or(0, |k| k.len()) as u64
                + std::mem::size_of_val(o.pick_path.as_slice()) as u64,
        )?;
    }
    for m in &assets.meshes {
        add(
            &mut n,
            m.key.len() as u64 + std::mem::size_of_val(m.submeshes.as_slice()) as u64,
        )?;
        for slot in &m.submeshes {
            add(
                &mut n,
                slot.default_material.as_ref().map_or(0, |s| s.len()) as u64,
            )?;
        }
    }
    for t in &assets.textures {
        add(
            &mut n,
            t.key.len() as u64 + std::mem::size_of_val(t.mips.as_slice()) as u64,
        )?;
    }
    for m in &assets.materials {
        add(&mut n, (m.key.len() + m.label.len()) as u64)?;
        for k in m.textures.texture_keys() {
            add(&mut n, k.len() as u64)?;
        }
    }
    for m in &assets.material_instances {
        add(
            &mut n,
            (m.key.len() + m.label.len() + m.parent.len()) as u64,
        )?;
        for k in m.overrides.textures.texture_keys() {
            add(&mut n, k.len() as u64)?;
        }
    }
    for o in &scene.objects {
        add(
            &mut n,
            std::mem::size_of_val(o.material.slots.as_slice()) as u64,
        )?;
        for k in &o.material.slots {
            add(&mut n, k.len() as u64)?;
        }
        for k in o.material.inline_textures.texture_keys() {
            add(&mut n, k.len() as u64)?;
        }
    }
    Ok(n)
}
