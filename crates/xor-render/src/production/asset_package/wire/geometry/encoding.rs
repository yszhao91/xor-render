use super::*;
pub(in crate::production::asset_package) fn write(
    w: &mut Writer,
    mesh: &RenderMeshAsset,
    banks: &SourceBanks<'_>,
) -> Result<(), Error> {
    w.string(&mesh.key)?;
    w.u64(mesh.revision)?;
    w.u32(banks.vertex(&mesh.vertices)?)?;
    w.u32(banks.index(&mesh.indices)?)?;

    w.boolean(mesh.uv1.is_some())?;
    if let Some(uv) = &mesh.uv1 {
        w.u32(banks.uv1(uv)?)?;
    }

    w.boolean(mesh.animation.is_some())?;
    if let Some(animation) = &mesh.animation {
        w.u32(banks.animation(animation)?)?;
    }

    w.u32(mesh.submeshes.len() as u32)?;
    for s in &mesh.submeshes {
        w.boolean(s.edge_indices.is_some())?;
        if let Some(edge) = &s.edge_indices {
            w.u32(banks.index(edge)?)?;
        }
        w.u32(s.index_start)?;
        w.u32(s.index_count)?;
        w.u32(s.material_slot)?;
        w.optional_string(&s.default_material)?;

        w.boolean(s.uv1_available)?;
        w.u32(s.tangent_tex_coord)?;

        super::super::surface::write_optional(
            w,
            &s.volume_transform,
            super::super::glass::write_metric,
        )?;
        super::contours::write(w, s.primitive)?;
    }
    Ok(())
}
