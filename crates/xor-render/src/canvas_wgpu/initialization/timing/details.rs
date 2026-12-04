//! 同一CreationTiming拥有的构造详情数据，不持资源或另建时钟服务。

#[derive(serde::Serialize)]
pub(super) struct FactorySample {
    pub(super) parent: &'static str,
    pub(super) owner: &'static str,
    pub(super) kind: &'static str,
    pub(super) name: &'static str,
    pub(super) wall_ms: f64,
}

#[derive(serde::Serialize)]
pub(super) struct Branch {
    pub(super) name: &'static str,
    pub(super) enabled: bool,
}

#[derive(serde::Serialize, Default)]
pub(super) struct ConstructorDetails {
    pub(super) samples: Vec<FactorySample>,
    pub(super) branches: Vec<Branch>,
}

impl ConstructorDetails {
    pub(super) fn report(self) -> serde_json::Value {
        serde_json::json!({
            "schema":"xor-renderer-constructor-stages/1",
            "scope":"disjoint_cpu_call_leaves_within_named_parents_no_gpu_completion",
            "samples":self.samples, "branches":self.branches,
            "submission": {
                "constructor_xor_queue_submit":"not_called_by_fixed_constructor_chain",
                "actual_owner":"xor_gpu::GpuContext::submit_frame",
                "constructor_submit_wall_ms":null, "constructor_gpu_completion_ms":null,
                "later_frame_scope":"original_render_inspect_separate_frame_index",
            },
        })
    }
}
