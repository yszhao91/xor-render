use super::{
    EncodedRenderAssetPackage, MAGIC, RenderAssetPackageError as Error,
    RenderAssetPackageLimits as Limits, RenderAssetPackageStats as Stats,
    banks::{SourceBanks, write_records},
    error::limit,
    io::Writer,
    material_budget, validation, wire,
};
use crate::production::{RenderAssetSnapshot, RuntimeRenderOptions};
use sha2::{Digest, Sha256};

/// 一次冷纯编码；原完整mip/作者floatbits与Arc等价类不改变。
pub fn encode_render_asset_package(
    assets: &RenderAssetSnapshot,
    options: &RuntimeRenderOptions,
    limits: Limits,
) -> Result<EncodedRenderAssetPackage, Error> {
    encode(assets, options, limits, None)
}

/// 当前场景沿同一bank/校验/编码发布；不根据能力切换包版本。
/// 引用闭包仍由调用者在原validate_render_scene_assets准入后发布。
pub fn encode_render_asset_package_for_scene(
    assets: &RenderAssetSnapshot,
    options: &RuntimeRenderOptions,
    scene: &crate::canvas_scene::CanvasSceneSnapshot,
    limits: Limits,
) -> Result<EncodedRenderAssetPackage, Error> {
    crate::canvas_scene::validate_hlod_groups(scene)
        .map_err(|e| Error::invalid("场景HLOD", "", e))?;
    crate::canvas_scene::validate_reflection_probe_directory(&scene.reflection_probes)
        .map_err(|e| Error::invalid("场景反射探针", "", e))?;
    crate::canvas_scene::validate_particle_emitters(&scene.particle_emitters)
        .map_err(|e| Error::invalid("粒子场景", "", e))?;
    for light in &scene.lights {
        light
            .local_shadow
            .validate()
            .map_err(|reason| Error::invalid("局部阴影", &light.id, reason))?;
    }
    for object in &scene.objects {
        if let Some(wind) = object.wind {
            wind.validate()
                .map_err(|e| Error::invalid("场景风动", &object.id, e))?;
        }
    }
    crate::canvas_scene::validate_terrain_directory(scene)
        .map_err(|e| Error::invalid("地形场景", "", e))?;
    encode(assets, options, limits, Some(scene))
}

fn encode(
    assets: &RenderAssetSnapshot,
    options: &RuntimeRenderOptions,
    limits: Limits,
    scene: Option<&crate::canvas_scene::CanvasSceneSnapshot>,
) -> Result<EncodedRenderAssetPackage, Error> {
    options
        .validate()
        .map_err(|e| Error::invalid("配置", "", e))?;
    // 当前格式保留Surface轮廓mask；尚未支持的原生线/点仍在bank摘要/分配前显式拒绝。
    for mesh in &assets.meshes {
        if mesh.submeshes.iter().any(|s| !s.primitive.is_surface()) {
            return Err(Error::invalid(
                "网格图元",
                &mesh.key,
                "当前发布包不支持原生线/点",
            ));
        }
    }
    let mut stats = Stats::default();
    validation::counts(assets, limits, &mut stats)?;
    // 联合raw/BC独占bank费用先拒绝，再执行冷内容摘要。
    let banks = SourceBanks::collect(assets, limits, &mut stats)?;
    super::program_budget::payload(assets, limits, &mut stats)?;
    if let Some(scene) = scene {
        super::program_budget::validate_render_scene_material_graphs(
            scene,
            limits,
            stats.decoded_unique_payload_bytes,
        )?;
    }
    validation::data(assets, limits, &mut stats)?;
    validation::policy(assets, options)?;
    drop(material_budget::compile(assets, limits, &mut stats)?);
    let mut records = banks.layout()?;
    let mut w = Writer::new(limits.max_metadata_bytes);
    w.bytes(MAGIC)?;
    w.u32(super::version::RENDER_ASSET_PACKAGE_VERSION)?;
    w.u32(0)?;
    w.u64(stats.payload_bytes)?;
    w.bytes(&[0; 32])?;
    for count in [
        records.len(),
        assets.textures.len(),
        assets.meshes.len(),
        assets.mesh_lods.len(),
        assets.materials.len(),
        assets.material_instances.len(),
    ] {
        w.u32(count as u32)?;
    }
    wire::options::write(&mut w, options)?;
    let bank_start = w.len();
    write_records(&mut w, &records)?;
    for t in &assets.textures {
        wire::texture::write(&mut w, t, &banks)?;
    }
    for m in &assets.meshes {
        wire::geometry::write(&mut w, m, &banks)?;
    }
    for l in &assets.mesh_lods {
        wire::lod::write(&mut w, l)?;
    }
    for m in &assets.materials {
        wire::material::write(&mut w, m)?;
    }
    for m in &assets.material_instances {
        wire::material::write_instance(&mut w, m)?;
    }
    {
        wire::normal_moments::write(&mut w, &assets.normal_statistics, &banks)?;
    }
    {
        wire::environments::write(&mut w, &assets.environments, &banks)?;
    }
    {
        wire::lightmaps::write(&mut w, &assets.lightmaps, &banks)?;
    }
    {
        wire::terrain::write(&mut w, &assets.terrain_grids, &banks)?;
    }
    {
        wire::terrain_control::write(&mut w, &assets.terrain_controls, &banks)?;
    }
    let mut metadata = w.finish();
    limit(
        "metadata字节",
        metadata.len() as u64,
        limits.max_metadata_bytes,
    )?;
    stats.metadata_bytes = metadata.len() as u64;
    // metadata全量限额先通过，才分配大型payload；补已规划的固定摘要字段。
    let payload = banks.payload(limits, &mut records, &stats, metadata.capacity() as u64)?;
    let payload_hash: [u8; 32] = Sha256::digest(&payload).into();
    metadata[24..56].copy_from_slice(&payload_hash);
    for (id, record) in records.iter().enumerate() {
        let start = bank_start + id * 57 + 25;
        metadata[start..start + 32].copy_from_slice(&record.hash);
    }
    let metadata_hash = Sha256::digest(&metadata).into();
    Ok(EncodedRenderAssetPackage {
        metadata,
        payload,
        metadata_hash,
        payload_hash,
        stats,
    })
}
