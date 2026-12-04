//! 冷捕获读取真实共享载荷；同mesh/texture只流式摘要一次，不逐帧哈希。
use super::context::{error, Hash, SourceContext};
use crate::canvas_scene::lightmap::CanvasLightmapError;
impl<'a> SourceContext<'a> {
    pub(super) fn mesh_digest(&mut self, key: &str) -> Result<[u8; 32], CanvasLightmapError> {
        if let Some(hash) = self.mesh_hashes.get(key) {
            return Ok(*hash);
        }
        let mesh = *self
            .meshes
            .get(key)
            .ok_or_else(|| error("静态网格来源缺失"))?;
        if mesh.animation.is_some() {
            return Err(error("动态模型不属于静态烘焙域"));
        }
        mesh.validate().map_err(|e| error(e.to_string()))?;
        let mut hash = Hash::new(&mut self.used);
        hash.value(&(
            &mesh.key,
            mesh.revision,
            mesh.indices.as_ref(),
            mesh.uv1.as_deref(),
        ))?;
        for vertex in mesh.vertices.iter() {
            hash.value(&(vertex.position, vertex.normal, vertex.uv, vertex.tangent))?;
        }
        for slot in &mesh.submeshes {
            hash.value(&(
                slot.index_start,
                slot.index_count,
                slot.material_slot,
                slot.uv1_available,
                slot.tangent_tex_coord,
                slot.volume_transform,
            ))?;
        }
        let result = hash.finish();
        self.mesh_hashes.insert(mesh.key.as_str(), result);
        Ok(result)
    }
    pub(super) fn texture_digest(&mut self, key: &str) -> Result<[u8; 32], CanvasLightmapError> {
        if let Some(hash) = self.texture_hashes.get(key) {
            return Ok(*hash);
        }
        let texture = *self
            .textures
            .get(key)
            .ok_or_else(|| error("有效材质纹理来源缺失"))?;
        texture.validate().map_err(|e| error(e.to_string()))?;
        if let Some(pair) = self.assets.normal_statistics(key) {
            pair.validate_against_author(texture)
                .map_err(|e| error(e.to_string()))?;
        }
        let mut hash = Hash::new(&mut self.used);
        hash.value(&(
            &texture.key,
            texture.revision,
            texture.srgb,
            texture.mip_provenance,
        ))?;
        for mip in &texture.mips {
            hash.value(&(mip.width, mip.height, mip.rgba8.len()))?;
            hash.bytes(&mip.rgba8)?;
        }
        if let Some(bc7) = &texture.cooked_bc7 {
            hash.value(&(
                bc7.author_mips_digest,
                bc7.encoder_profile_fingerprint,
                bc7.encoded_payload_digest,
            ))?;
            for mip in &bc7.mips {
                hash.value(&(mip.width, mip.height, mip.blocks.len()))?;
                hash.bytes(&mip.blocks)?;
            }
        }
        if let Some(pair) = self.assets.normal_statistics(key) {
            let p = &pair.chain.provenance;
            hash.value(&(
                p.version,
                p.source_extent,
                p.source_y,
                p.flags.bits(),
                p.source_digest,
                p.author_mips_digest,
                p.moments_digest,
                p.algorithm_fingerprint,
            ))?;
        }
        let result = hash.finish();
        self.texture_hashes.insert(texture.key.as_str(), result);
        Ok(result)
    }
}
