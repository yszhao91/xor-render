//! 共享网格和图片只摘要一次；保实际作者层、压缩派生和统计配对。
use super::{context::SourceContext, invalid, map_hash, CanonicalHash};
use crate::canvas_scene::CanvasHlodError;

impl<'a, C: Copy + Into<f64>> SourceContext<'a, C> {
    pub(super) fn mesh_digest(&mut self, key: &'a str) -> Result<[u8; 32], CanvasHlodError> {
        if let Some(cache) = self.cache {
            return cache
                .meshes
                .get(key)
                .and_then(|m| m.digest)
                .ok_or_else(|| invalid(key, "冷摘要缺失或动态网格不适用"));
        }
        if let Some(hash) = self.mesh_hashes.get(key) {
            return Ok(*hash);
        }
        let mesh = *self
            .meshes
            .get(key)
            .ok_or_else(|| invalid(key, "网格不存在"))?;
        if mesh.animation.is_some() {
            return Err(invalid(key, "首层代理不能捕获动态蒙皮或morph源"));
        }
        mesh.validate().map_err(|_| invalid(key, "网格数据无效"))?;
        let mut hash = CanonicalHash::new(&mut self.used, self.limit);
        hash.value(&(
            &mesh.key,
            mesh.revision,
            mesh.vertices.len(),
            mesh.indices.len(),
            mesh.submeshes.len(),
        ))
        .map_err(map_hash)?;
        for v in mesh.vertices.iter() {
            hash.value(&(v.position, v.normal, v.uv, v.tangent))
                .map_err(map_hash)?;
        }
        hash.value(mesh.indices.as_ref()).map_err(map_hash)?;
        hash.value(&mesh.uv1.as_deref()).map_err(map_hash)?;
        for slot in &mesh.submeshes {
            hash.value(&(
                slot.index_start,
                slot.index_count,
                slot.material_slot,
                slot.uv1_available,
                slot.tangent_tex_coord,
                slot.volume_transform,
                &slot.default_material,
                slot.edge_indices.as_deref(),
            ))
            .map_err(map_hash)?;
        }
        let digest = hash.finish();
        self.mesh_hashes.insert(key, digest);
        Ok(digest)
    }
    pub(super) fn texture_digest(&mut self, key: &'a str) -> Result<[u8; 32], CanvasHlodError> {
        if let Some(cache) = self.cache {
            return cache
                .textures
                .get(key)
                .copied()
                .ok_or_else(|| invalid(key, "冷纹理摘要缺失"));
        }
        if let Some(hash) = self.texture_hashes.get(key) {
            return Ok(*hash);
        }
        let texture = *self
            .textures
            .get(key)
            .ok_or_else(|| invalid(key, "纹理不存在"))?;
        texture
            .validate()
            .map_err(|_| invalid(key, "纹理或压缩派生无效"))?;
        let pair = self.assets.normal_statistics(key);
        if let Some(pair) = pair {
            pair.validate_against_author(texture)
                .map_err(|_| invalid(key, "统计与实际作者链不配对"))?;
        }
        let mut hash = CanonicalHash::new(&mut self.used, self.limit);
        hash.value(&(
            &texture.key,
            texture.revision,
            texture.srgb,
            texture.mip_provenance,
            texture.mips.len(),
        ))
        .map_err(map_hash)?;
        for mip in &texture.mips {
            hash.value(&(mip.width, mip.height, mip.rgba8.len()))
                .map_err(map_hash)?;
            hash.bytes(&mip.rgba8).map_err(map_hash)?;
        }
        hash.value(&texture.cooked_bc7.is_some())
            .map_err(map_hash)?;
        if let Some(bc7) = &texture.cooked_bc7 {
            hash.value(&(
                bc7.author_mips_digest,
                bc7.encoder_profile_fingerprint,
                bc7.encoded_payload_digest,
                bc7.mips.len(),
            ))
            .map_err(map_hash)?;
            for mip in &bc7.mips {
                hash.value(&(mip.width, mip.height, mip.blocks.len()))
                    .map_err(map_hash)?;
                hash.bytes(&mip.blocks).map_err(map_hash)?;
            }
        }
        hash.value(&pair.is_some()).map_err(map_hash)?;
        if let Some(pair) = pair {
            let p = &pair.chain.provenance;
            // 上面已核实摘要与实际两面；所有身份字段仍进入来源证明。
            hash.value(&(
                p.version,
                p.source_extent,
                p.source_y,
                p.flags.bits(),
                p.source_digest,
                p.author_mips_digest,
                p.moments_digest,
                p.algorithm_fingerprint,
                pair.texture_revision,
            ))
            .map_err(map_hash)?;
            for mip in &pair.chain.mips {
                hash.value(&(
                    mip.width,
                    mip.height,
                    mip.mean_qxx.len(),
                    mip.qyy_cross.len(),
                ))
                .map_err(map_hash)?;
                hash.bytes(&mip.mean_qxx).map_err(map_hash)?;
                hash.bytes(&mip.qyy_cross).map_err(map_hash)?;
            }
        }
        let digest = hash.finish();
        self.texture_hashes.insert(key, digest);
        Ok(digest)
    }
}
