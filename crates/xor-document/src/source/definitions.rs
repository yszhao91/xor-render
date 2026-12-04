//! 各源类型独立Schema/模板的静态装配；不在聚合文件实现字段规则。
use crate::NativeKind;
use serde_json::Value;
use std::collections::BTreeMap;
pub(super) fn load() -> BTreeMap<NativeKind, Value> {
    [
        (
            NativeKind::Assembly,
            include_str!("../../formats/assembly.json"),
        ),
        (
            NativeKind::Sketch,
            include_str!("../../formats/sketch.json"),
        ),
        (
            NativeKind::Constraint,
            include_str!("../../formats/constraint.json"),
        ),
        (
            NativeKind::Generator,
            include_str!("../../formats/generator.json"),
        ),
        (
            NativeKind::AnimationGraph,
            include_str!("../../formats/animation-graph.json"),
        ),
        (
            NativeKind::Behavior,
            include_str!("../../formats/behavior.json"),
        ),
        (
            NativeKind::AudioGraph,
            include_str!("../../formats/audio-graph.json"),
        ),
        (
            NativeKind::Effect,
            include_str!("../../formats/effect.json"),
        ),
        (NativeKind::Study, include_str!("../../formats/study.json")),
        (
            NativeKind::Drawing,
            include_str!("../../formats/drawing.json"),
        ),
        (
            NativeKind::Material,
            include_str!("../../formats/material-v4.json"),
        ),
        (
            NativeKind::EngineeringMaterial,
            include_str!("../../formats/engineering-material.json"),
        ),
        (
            NativeKind::PhysicsMaterial,
            include_str!("../../formats/physics-material.json"),
        ),
        (
            NativeKind::Texture,
            include_str!("../../formats/texture.json"),
        ),
        (
            NativeKind::Skeleton,
            include_str!("../../formats/skeleton.json"),
        ),
        (
            NativeKind::Animation,
            include_str!("../../formats/animation.json"),
        ),
        (
            NativeKind::Sequence,
            include_str!("../../formats/sequence.json"),
        ),
        (NativeKind::Ui, include_str!("../../formats/ui.json")),
        (
            NativeKind::Terrain,
            include_str!("../../formats/terrain.json"),
        ),
        (
            NativeKind::Environment,
            include_str!("../../formats/environment.json"),
        ),
        (
            NativeKind::Vegetation,
            include_str!("../../formats/vegetation.json"),
        ),
        (NativeKind::Table, include_str!("../../formats/table.json")),
        (
            NativeKind::Schedule,
            include_str!("../../formats/schedule.json"),
        ),
        (
            NativeKind::Events,
            include_str!("../../formats/events.json"),
        ),
        (NativeKind::Run, include_str!("../../formats/run.json")),
        (NativeKind::State, include_str!("../../formats/state.json")),
        (
            NativeKind::Result,
            include_str!("../../formats/result.json"),
        ),
        (
            NativeKind::Report,
            include_str!("../../formats/report.json"),
        ),
    ]
    .into_iter()
    .map(|(kind, source)| {
        (
            kind,
            serde_json::from_str(source).expect("内置类型定义必须通过CI合同"),
        )
    })
    .collect()
}
