//! 选中动态场景的唯一源目录；捕获与几何重排共享本目录。
use super::*;
use std::collections::{BTreeMap, BTreeSet};
mod animation;
mod capacity;
mod codec;
mod read_plan;
pub(super) use capacity::{preflight, skin_preflight};
pub use codec::*;
pub use read_plan::{plan_model_dynamic_scene, ModelDynamicSceneReadPlan};
mod graph;
mod skin;
mod validation;
mod weights;
pub(super) mod wire;
pub(super) use validation::{validate, working_bytes};
pub(super) use weights::{binding, joint_bounds, joint_bounds_rows, vertices};

pub(super) struct DynamicImport {
    pub scene: ModelDynamicScene,
    pub skins: BTreeMap<u32, u32>,
}

/// 所有实际IBM/动画buffer必须在同次捕获前加入完整proof依赖。
pub(super) fn buffers(
    document: &gltf::Document,
    json: &serde_json::Value,
    selection: &scene::Selection,
    used: &mut BTreeSet<usize>,
) -> XorResult<()> {
    for node in document
        .nodes()
        .filter(|n| selection.nodes.contains(&n.index()))
    {
        if let Some(skin) = node.skin() {
            if json["skins"][skin.index()]["extensions"]
                .as_object()
                .is_some_and(|e| !e.is_empty())
            {
                return Err(XorError::message("实际skin扩展不支持"));
            }
            if let Some(accessor) = skin.inverse_bind_matrices() {
                strict::accessor_buffer(&accessor, used)?;
            }
        }
    }
    for clip in document.animations().filter(|clip| {
        clip.channels()
            .any(|c| selection.nodes.contains(&c.target().node().index()))
    }) {
        let raw = &json["animations"][clip.index()];
        if raw["extensions"].as_object().is_some_and(|e| !e.is_empty()) {
            return Err(XorError::message("实际动画扩展不支持"));
        }
        for channel in clip
            .channels()
            .filter(|c| selection.nodes.contains(&c.target().node().index()))
        {
            let raw_channel = &raw["channels"][channel.index()];
            let raw_sampler = &raw["samplers"][channel.sampler().index()];
            if [
                raw_channel.get("extensions"),
                raw_channel["target"].get("extensions"),
                raw_sampler.get("extensions"),
            ]
            .into_iter()
            .flatten()
            .any(|e| e.as_object().is_some_and(|e| !e.is_empty()))
            {
                return Err(XorError::message("实际channel/sampler扩展不支持"));
            }
            strict::accessor_buffer(&channel.sampler().input(), used)?;
            if channel.target().property() == gltf::animation::Property::MorphTargetWeights {
                morph::accessors::collect_accessor(&channel.sampler().output(), used)?;
            } else {
                strict::accessor_buffer(&channel.sampler().output(), used)?;
            }
        }
    }
    Ok(())
}

pub(super) fn load(
    document: &gltf::Document,
    json: &serde_json::Value,
    selection: &scene::Selection,
    buffers: &[gltf::buffer::Data],
    settings: &ModelImportSettings,
    limits: ModelImportLimits,
) -> XorResult<DynamicImport> {
    let (nodes, directory) = graph::nodes(document, json, selection)?;
    let (skins, skin_directory) = skin::load(document, selection, &directory, &nodes, buffers)?;
    let clips = if settings.import_animations {
        animation::load(document, &nodes, &directory, buffers)?
    } else {
        if document.animations().any(|a| {
            a.channels()
                .any(|c| directory.contains_key(&(c.target().node().index() as u32)))
        }) {
            return Err(XorError::message("选中动态动画不可通过关闭导入静默丢弃"));
        }
        Vec::new()
    };
    let scene = ModelDynamicScene {
        import_scale: settings.scale,
        nodes,
        skins,
        clips,
    };
    validate(&scene, limits)?;
    Ok(DynamicImport {
        scene,
        skins: skin_directory,
    })
}
