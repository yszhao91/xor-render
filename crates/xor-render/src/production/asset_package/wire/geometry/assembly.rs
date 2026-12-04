use super::*;
impl WireMesh {
    pub fn into_asset(self, banks: &DecodedBanks) -> Result<RenderMeshAsset, Error> {
        let mut submeshes = vector(self.submeshes.len())?;
        for s in self.submeshes {
            submeshes.push(RenderSubmesh {
                primitive: s.primitive,
                edge_indices: s.edge.map(|id| banks.index(id)).transpose()?,
                index_start: s.start,
                index_count: s.count,
                material_slot: s.slot,
                default_material: s.material,
                uv1_available: s.uv1_available,
                tangent_tex_coord: s.tangent_tex_coord,
                volume_transform: s.volume_transform,
            });
        }
        Ok(RenderMeshAsset {
            key: self.key,
            revision: self.revision,
            vertices: banks.vertex(self.vertex)?,
            indices: banks.index(self.index)?,
            uv1: self.uv1.map(|id| banks.uv1(id)).transpose()?,
            submeshes,
            animation: self.animation.map(|id| banks.animation(id)).transpose()?,
        })
    }
}
