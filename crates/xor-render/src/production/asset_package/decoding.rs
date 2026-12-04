use super::{
    LoadedRenderAssets, MAGIC, RenderAssetPackageError as Error,
    RenderAssetPackageLimits as Limits, RenderAssetPackageStats as Stats,
    banks::{self, DecodedBanks, read_records},
    error::{add, limit},
    io::{Reader, vector},
    material_budget, validation, wire, wire_validation,
};
use crate::production::RenderAssetSnapshot;
use sha2::{Digest, Sha256};
use std::sync::Arc;

/// 无IO、无GPU；所有wire/count/address/摘要/type先验证，再创建唯一typed banks。
pub fn decode_render_asset_package(
    metadata: &[u8],
    payload: &[u8],
    limits: Limits,
) -> Result<LoadedRenderAssets, Error> {
    limit(
        "metadata字节",
        metadata.len() as u64,
        limits.max_metadata_bytes,
    )?;
    limit(
        "payload字节",
        payload.len() as u64,
        limits.max_payload_bytes,
    )?;
    let mut r = Reader::new(metadata, limits);
    if r.take(8)? != MAGIC {
        return Err(Error::invalid("头", "", "magic不匹配"));
    }
    let version = r.u32()?;
    super::version::validate(version)?;
    if r.u32()? != 0 {
        return Err(Error::invalid("头", "", "未知flags"));
    }
    if r.u64()? != payload.len() as u64 {
        return Err(Error::invalid("头", "", "payload声明长度不匹配"));
    }
    let digest: [u8; 32] = r.take(32)?.try_into().unwrap();
    if <[u8; 32]>::from(Sha256::digest(payload)) != digest {
        return Err(Error::IntegrityMismatch { record: None });
    }
    let mut counts = [0u32; 6];
    for count in &mut counts {
        *count = r.u32()?;
    }
    limit(
        "bank记录数",
        counts[0].into(),
        limits.max_blob_records.into(),
    )?;
    let mut total = 0;
    for count in &counts[1..] {
        add(
            "资产总数",
            &mut total,
            (*count).into(),
            limits.max_asset_records.into(),
        )?;
    }
    let options = wire::options::read(&mut r)?;
    let mut stats = Stats {
        metadata_bytes: metadata.len() as u64,
        ..Stats::default()
    };
    let records = read_records(&mut r, counts[0], payload, &mut stats)?;
    let mut used = vector(records.len())?;
    used.resize(records.len(), false);
    let n = r.check_count(counts[1], 17)?;
    let mut textures = vector(n)?;
    for _ in 0..n {
        textures.push(wire::texture::read(&mut r, &records, &mut used)?);
    }
    let n = r.check_count(counts[2], 24)?;
    let mut meshes = vector(n)?;
    for _ in 0..n {
        meshes.push(wire::geometry::read(&mut r, &records, &mut used)?);
    }
    let n = r.check_count(counts[3], 24)?;
    let mut mesh_lods = vector(n)?;
    for _ in 0..n {
        mesh_lods.push(wire::lod::read(&mut r)?);
    }
    r.seed_program_payload(stats.decoded_unique_payload_bytes);
    let n = r.check_count(counts[4], 76)?;
    let mut materials = vector(n)?;
    for _ in 0..n {
        materials.push(wire::material::read(&mut r)?);
    }
    let n = r.check_count(counts[5], 32)?;
    let mut material_instances = vector(n)?;
    for _ in 0..n {
        material_instances.push(wire::material::read_instance(&mut r)?);
    }
    let normal_statistics = { wire::normal_moments::read(&mut r, &records, &mut used, total)? };
    wire::normal_moments::validate_all(&normal_statistics, &textures, &records, payload, &mut r)?;
    let mut directory_count = total;
    add(
        "资产总数",
        &mut directory_count,
        normal_statistics.len() as u64,
        limits.max_asset_records.into(),
    )?;
    let environments = { wire::environments::read(&mut r, &records, &mut used, directory_count)? };
    wire::environments::validate_all(&environments, &records)?;
    let lightmaps = {
        wire::lightmaps::read(
            &mut r,
            &records,
            &mut used,
            directory_count + environments.len() as u64,
        )?
    };
    wire::lightmaps::validate_all(&lightmaps)?;
    let terrains = {
        wire::terrain::read(
            &mut r,
            &records,
            &mut used,
            directory_count + environments.len() as u64 + lightmaps.len() as u64,
        )?
    };
    let controls = {
        wire::terrain_control::read(
            &mut r,
            &records,
            &mut used,
            directory_count
                + environments.len() as u64
                + lightmaps.len() as u64
                + terrains.len() as u64,
        )?
    };
    stats.decoded_unique_payload_bytes = r.program_payload();
    r.finish()?;
    if used.contains(&false) {
        return Err(Error::invalid("bank", "", "存在未引用记录"));
    }
    let mut assets = RenderAssetSnapshot {
        textures: Vec::new(),
        normal_statistics: Vec::new(),
        environments: Vec::new(),
        lightmaps: Vec::new(),
        meshes: Vec::new(),
        terrain_grids: Vec::new(),
        terrain_controls: Vec::new(),
        mesh_lods,
        materials,
        material_instances,
    };
    wire_validation::validate(&textures, &meshes, &assets, &options)?;
    banks::animation::validate_all(&meshes, &records, payload, limits)?;
    wire::texture_bc7::validate_all(&textures, &records, payload)?;
    // 字符串/记录已由Reader限额；继承放大与语义先拒绝，不等大bank分配后才发现。
    drop(material_budget::compile(&assets, limits, &mut stats)?);
    wire::terrain_preflight::validate(
        &terrains,
        &meshes,
        &records,
        payload,
        limits,
        stats.decoded_unique_payload_bytes,
    )?;
    let mut banks = DecodedBanks::new(
        &records,
        payload,
        limits,
        stats.decoded_unique_payload_bytes,
    )?;
    let mut chains = wire::texture_bc7::DecodedChains::new();
    assets.textures = vector(textures.len())?;
    for t in textures {
        assets.textures.push(t.into_asset(&banks, &mut chains)?);
    }
    assets.meshes = vector(meshes.len())?;
    for m in meshes {
        assets.meshes.push(m.into_asset(&banks)?);
    }
    assets.terrain_grids = wire::terrain::into_assets(terrains, &banks, &assets.meshes, limits)?;
    for pair in &assets.terrain_grids {
        super::error::add(
            "地形派生实际容量",
            &mut stats.decoded_unique_payload_bytes,
            pair.derived_bytes(),
            limits.max_decoded_payload_bytes,
        )?;
    }
    assets.terrain_controls = wire::terrain_control::into_assets(controls, &banks)?;
    assets.normal_statistics = wire::normal_moments::into_assets(normal_statistics, &banks)?;
    assets.environments = wire::environments::into_assets(environments, &mut banks)?;
    assets.lightmaps = wire::lightmaps::into_assets(
        lightmaps,
        &mut banks,
        limits,
        stats.decoded_unique_payload_bytes,
        payload.len() as u64,
    )?;
    validation::data(&assets, limits, &mut stats)?;
    validation::policy(&assets, &options)?;
    Ok(LoadedRenderAssets {
        package_version: version,
        assets: Arc::new(assets),
        options,
        stats,
    })
}
