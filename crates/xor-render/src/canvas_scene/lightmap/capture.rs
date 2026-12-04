//! 真正作者静态域的冷receipt；不是外部baker完成物理积分的证明。
#[path = "capture/assets.rs"]
mod assets;
#[path = "capture/context.rs"]
mod context;
#[path = "capture/dynamic.rs"]
mod dynamic;
#[path = "capture/material.rs"]
mod material;
#[path = "capture/objects.rs"]
mod objects;
use super::CanvasLightmapError;
use crate::{
    canvas_scene::{CanvasSceneSnapshot, EnvironmentMode},
    production::RenderAssetSnapshot,
};
use context::{Hash, SourceContext};
use xor_asset::LightmapBakeSourceProof;

/// 被排除的动态来源仍保原渲染，不参与静态烘焙，不让静态房间随pose失效。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightmapBakeSourceCapture {
    pub proof: LightmapBakeSourceProof,
    pub static_object_count: u32,
    /// 与本次capture唯一静态域同版；稀疏TRS只查成员，不热扫mesh/HDR。
    pub static_object_ids: Vec<String>,
    pub unsupported_dynamic_ids: Vec<String>,
}
/// 只在冷来源/实际geometry、material、lighting、作者TRS变更时调用。
/// world调用者必须借原f64权威源；禁止从局部f32+origin近似反推receipt。
pub fn capture_lightmap_bake_source<C: Copy + Into<f64>>(
    scene: &CanvasSceneSnapshot<C>,
    assets: &RenderAssetSnapshot,
) -> Result<LightmapBakeSourceCapture, CanvasLightmapError> {
    let mut ctx = SourceContext::new(scene, assets)?;
    let mut roots = Vec::new();
    let mut dynamic = Vec::new();
    roots
        .try_reserve_exact(scene.objects.len())
        .map_err(context::allocation)?;
    for object in &scene.objects {
        if !object.renderable
            || !(object.visible
                || object.shadow_caster_policy.keeps_geometry(
                    object.visible,
                    object.renderable,
                    object.cast_shadows,
                ))
        {
            continue;
        }
        if object.wind.is_some_and(|wind| wind.enabled) {
            dynamic.try_reserve(1).map_err(context::allocation)?;
            dynamic.push(object.id.clone());
            continue;
        }
        if let Some(key) = object.mesh_asset.as_deref() {
            if ctx.is_dynamic_mesh(key)? {
                dynamic.try_reserve(1).map_err(context::allocation)?;
                dynamic.push(object.id.clone());
                continue;
            }
        }
        roots.push((object.id.as_str(), ctx.object_digest(object)?));
    }
    roots.sort_unstable_by_key(|entry| entry.0);
    dynamic.sort_unstable();
    let count = u32::try_from(roots.len()).map_err(|_| context::error("静态目录计数溢出"))?;
    let mut static_object_ids = Vec::new();
    static_object_ids
        .try_reserve_exact(roots.len())
        .map_err(context::allocation)?;
    static_object_ids.extend(roots.iter().map(|(id, _)| (*id).to_owned()));
    let mut digest = ctx.digest(&roots)?;
    let mut lights = Vec::new();
    lights
        .try_reserve_exact(scene.lights.len())
        .map_err(context::allocation)?;
    let mut light_ids = std::collections::BTreeSet::new();
    for (index, light) in scene.lights.iter().enumerate() {
        if !light.enabled || scene.environment.is_weather_light(index, light) {
            continue;
        }
        if light.id.is_empty() || light.id.len() > 2048 || !light_ids.insert(light.id.as_str()) {
            return Err(context::error("静态灯身份为空/重复/超限"));
        }
        if light.headlight {
            return Err(context::error("相机附着headlight不能参与静态烘焙域"));
        }
        let position = light.position.map(Into::into);
        if position.iter().any(|v: &f64| !v.is_finite()) {
            return Err(context::error("静态灯位置无效"));
        }
        if light
            .direction
            .iter()
            .chain(&light.color)
            .copied()
            .chain([light.intensity, light.range, light.spot_outer_angle_degrees])
            .any(|v| !v.is_finite())
        {
            return Err(context::error("静态灯参数非有限"));
        }
        lights.push((
            light.id.as_str(),
            ctx.digest(&(
                &light.id,
                light.kind,
                position.map(f64::to_bits),
                light.direction,
                light.color,
                light.intensity,
                light.range,
                light.spot_outer_angle_degrees,
                light.illumination_mask,
                light.shadow_caster_mask,
                light.local_shadow,
            ))?,
        ));
    }
    lights.sort_unstable_by_key(|entry| entry.0);
    let environment = scene
        .environment
        .validate()
        .map_err(|e| context::error(e.to_string()))?;
    let hdr = if environment.mode == EnvironmentMode::HdrIbl {
        let key = environment
            .asset_key
            .as_ref()
            .ok_or_else(|| context::error("静态HDR来源未声明"))?;
        let source = assets
            .environment(key)
            .ok_or_else(|| context::error("静态HDR来源尚未Ready"))?;
        // 不只信任key/revision：同身份内容变化也必须使旧烘焙陈旧。
        let mut hash = Hash::new(&mut ctx.used);
        let metadata = source.metadata();
        hash.value(&(
            key,
            source.revision(),
            source.width(),
            source.height(),
            metadata.payload_version(),
            metadata.colorimetry() as u8,
            metadata.exposure_values(),
            metadata.exposure_encoded(),
            metadata.exposure_product(),
            metadata.declared_primaries(),
        ))?;
        for pixel in source.rgba32f() {
            hash.value(&pixel.map(f32::to_bits))?;
        }
        Some(hash.finish())
    } else {
        None
    };
    let mut final_hash = Hash::new(&mut ctx.used);
    final_hash.value(&(digest, lights, environment.static_environment(), hdr))?;
    digest = final_hash.finish();
    Ok(LightmapBakeSourceCapture {
        proof: LightmapBakeSourceProof {
            version: LightmapBakeSourceProof::VERSION,
            digest,
        },
        static_object_count: count,
        static_object_ids,
        unsupported_dynamic_ids: dynamic,
    })
}
