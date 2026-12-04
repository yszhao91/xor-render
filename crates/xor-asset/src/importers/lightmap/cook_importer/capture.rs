//! 有界主源与外部HDR捕获；路径边界先于像素与producer分配。
use super::super::{
    encode_lightmap_payload, error, manifest::parse_manifest, LightmapPayload,
    LightmapPayloadLimits,
};
use crate::{ImportedSourceDependency, ImportedSourceOutput, ImportedSourceProof};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};
use xor_base::XorResult;

pub(super) fn cook(
    path: &Path,
    root: Option<&Path>,
    limits: LightmapPayloadLimits,
) -> XorResult<ImportedSourceOutput> {
    if !path
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("lightmap"))
    {
        return Err(error("lightmap Cook主源必须是.lightmap manifest"));
    }
    let directory = path.parent().unwrap_or(Path::new("."));
    let root = root.unwrap_or(directory);
    validate_source(root, path)?;
    let manifest_bytes = read(path, limits.max_manifest_bytes.min(65536), limits)?;
    let manifest = parse_manifest(&manifest_bytes, limits)?;
    let hdr = directory.join(&manifest.hdr_path);
    validate_source(root, &hdr)?;
    let retained = limits
        .retained_source_bytes
        .checked_add(manifest_bytes.len() as u64)
        .and_then(|n| n.checked_add(manifest.dynamic_capacity_bytes().ok()?))
        .ok_or_else(|| error("lightmap捕获主manifest retained溢出"))?;
    let hdr_limits = LightmapPayloadLimits {
        retained_source_bytes: retained,
        ..limits
    };
    let hdr_bytes = read(&hdr, 128 << 20, hdr_limits)?;
    let context = crate::EnvironmentImportContext {
        max_dimension: limits.max_dimension.min(4096),
        max_cpu_peak_bytes: limits.max_cpu_peak_bytes.min(1 << 30),
        retained_source_bytes: retained,
        ..Default::default()
    };
    let (width, height, rgba, metadata) =
        crate::importers::environment::radiance_image::decode_image(&hdr_bytes, context)
            .map_err(|e| error(format!("lightmap HDR失败: {e}")))?;
    let resident = retained
        .checked_add(hdr_bytes.len() as u64)
        .ok_or_else(|| error("lightmap实际源联合retained溢出"))?;
    let typed_limits = LightmapPayloadLimits {
        retained_source_bytes: resident,
        ..limits
    };
    let payload = LightmapPayload::from_rgba32f(
        width,
        height,
        rgba.into(),
        manifest,
        metadata,
        typed_limits,
    )?;
    let data = encode_lightmap_payload(&payload, typed_limits)?;
    // Proof保留manifest与HDR实际消耗的同bytes；发布尾会再冷验源未改变。
    let source_proof = ImportedSourceProof {
        main: ImportedSourceDependency::from_bytes(root, path, &manifest_bytes)?,
        external: vec![ImportedSourceDependency::from_bytes(
            root, &hdr, &hdr_bytes,
        )?],
    };
    Ok(ImportedSourceOutput {
        data,
        dependencies: Vec::new(),
        source_proof: Some(source_proof),
    })
}
fn read(path: &Path, cap: u64, limits: LightmapPayloadLimits) -> XorResult<Vec<u8>> {
    let mut file = File::open(path).map_err(|e| error(e.to_string()))?;
    let length = file.metadata().map_err(|e| error(e.to_string()))?.len();
    if length > cap {
        return Err(error("lightmap实际source超过有界文件长度"));
    }
    limits.admit(length, 0, 65536, 0)?;
    let length = usize::try_from(length).map_err(|_| error("lightmapsource usize溢出"))?;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(length)
        .map_err(|e| error(e.to_string()))?;
    bytes.resize(length, 0);
    file.read_exact(&mut bytes)
        .map_err(|e| error(e.to_string()))?;
    if file.read(&mut [0]).map_err(|e| error(e.to_string()))? != 0 {
        return Err(error("lightmap source在捕获期间增长"));
    }
    Ok(bytes)
}
fn validate_source(root: &Path, source: &Path) -> XorResult<()> {
    let absolute: PathBuf = std::path::absolute(source).map_err(|e| error(e.to_string()))?;
    for ancestor in absolute.ancestors() {
        let meta = std::fs::symlink_metadata(ancestor).map_err(|e| error(e.to_string()))?;
        if meta.file_type().is_symlink() || is_reparse(&meta) {
            return Err(error("lightmap source禁止symlink/junction"));
        }
    }
    let root = root.canonicalize().map_err(|e| error(e.to_string()))?;
    let actual = absolute.canonicalize().map_err(|e| error(e.to_string()))?;
    let assets = root.join("Assets");
    let boundary = if assets.is_dir() { assets } else { root };
    if !actual.starts_with(&boundary) || !actual.is_file() {
        return Err(error("lightmap实际主/HDR source越过项目Assets边界"));
    }
    Ok(())
}
#[cfg(windows)]
fn is_reparse(metadata: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes() & 0x400 != 0
}
#[cfg(not(windows))]
fn is_reparse(_: &std::fs::Metadata) -> bool {
    false
}
