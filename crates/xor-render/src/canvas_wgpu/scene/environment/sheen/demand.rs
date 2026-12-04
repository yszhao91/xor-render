//! 材质176B的实际声明位；纹理声明已经由from_inline投影到同一bit1。
use crate::canvas_wgpu::scene::{materials::MaterialParameters, mesh::SceneMesh};
pub(in crate::canvas_wgpu::scene) fn declared(p: MaterialParameters) -> bool {
    p.flags[0] <= 0.5 && (p.anisotropy[3] as u32 & 2) != 0
}
pub(in crate::canvas_wgpu::scene) fn count_mesh(mesh: &SceneMesh) -> usize {
    mesh.instance_materials
        .iter()
        .filter(|slot| {
            mesh.material_parameters
                .get(**slot as usize)
                .is_some_and(|p| declared(*p))
        })
        .count()
}
