//! 仅设备/项目/等待胶水；所有编译、资源和执行都调用公共Host接口。
use super::super::*;
use crate::canvas_wgpu::WgpuCanvasRenderer;
use crate::production::{ProductionRendererConfig, ShadowQuality};
use std::{path::PathBuf, sync::Arc};
use web_time::{Duration, SystemTime, UNIX_EPOCH};
use xor_asset::{
    shader_module_asset::{
        CookedShaderModule, ModuleCompileRequest, ShaderModuleLimits, ShaderModuleTarget,
    },
    AssetIdentityStore, ImportPipeline,
};
use xor_gpu::{GpuContext, GpuInstance};
pub(super) fn context() -> Arc<GpuContext> {
    let backend = match std::env::var("XOR_RENDER_TEST_BACKEND").as_deref() {
        Ok("dx12") => wgpu::Backends::DX12,
        Ok("vulkan") => wgpu::Backends::VULKAN,
        Err(_) => wgpu::Backends::PRIMARY,
        Ok(other) => panic!("未知后端{other}"),
    };
    let instance = GpuInstance::new(wgpu::InstanceDescriptor {
        backends: backend,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let context = pollster::block_on(GpuContext::request_owned(
        instance,
        &wgpu::RequestAdapterOptions::default(),
        |_| wgpu::DeviceDescriptor::default(),
    ))
    .expect("实际设备不可静默跳过");
    let actual = context.adapter().get_info();
    assert!(backend.contains(match actual.backend {
        wgpu::Backend::Dx12 => wgpu::Backends::DX12,
        wgpu::Backend::Vulkan => wgpu::Backends::VULKAN,
        _ => panic!("非验收后端{actual:?}"),
    }));
    eprintln!(
        "Compute Host adapter={actual:?}; features={:?}; limits={:?}",
        context.device().features(),
        context.device().limits()
    );
    context
}
pub(super) fn config() -> ProductionRendererConfig {
    ProductionRendererConfig {
        gpu_visibility: false,
        gpu_local_lights: false,
        gpu_environment_ibl: false,
        default_directional_light_when_empty: false,
        shadow_quality: ShadowQuality::Disabled,
        bloom: crate::production::BloomConfig {
            enabled: false,
            ..Default::default()
        },
        ..Default::default()
    }
}
pub(super) fn renderer(
    context: &Arc<GpuContext>,
    config: ProductionRendererConfig,
) -> WgpuCanvasRenderer {
    WgpuCanvasRenderer::try_with_context(context, wgpu::TextureFormat::Rgba8UnormSrgb, 1, config)
        .unwrap()
}
pub(super) struct Project {
    pub root: PathBuf,
    pipeline: ImportPipeline,
}
impl Project {
    pub fn new(label: &str) -> Self {
        let examples = PathBuf::from(
            std::env::var_os("XOR_ACCEPTANCE_EXAMPLES_DIR")
                .expect("必须显式指定可写的examples目录，保留真实验收项目"),
        );
        assert_eq!(
            examples.file_name().and_then(|n| n.to_str()),
            Some("examples")
        );
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        // 可变验收作者统一留在examples/.test-runs；不污染持久演示目录。
        let runs = examples.join(".test-runs");
        std::fs::create_dir_all(&runs).unwrap();
        let root = runs.join(format!(
            "xsl-compute-host-{label}-{}-{unique}",
            std::process::id()
        ));
        std::fs::create_dir(&root).expect("不得覆盖既有验收项目");
        std::fs::create_dir_all(root.join("Assets/Compute")).unwrap();
        std::fs::write(
            root.join("ComputeHost.xp"),
            br#"{"format":"xor-project","schema_version":2,"name":"ComputeHostGPU"}"#,
        )
        .unwrap();
        // 夹具随crate发行；字节来自原作者冻结快照，仍写入真实项目后经过原导入/Cook链。
        let authors: [(&str, &[u8]); 2] = [
            ("xsl", include_bytes!("fixtures/reverse.xsl")),
            ("wgsl", include_bytes!("fixtures/reverse.wgsl")),
        ];
        for (extension, bytes) in authors {
            std::fs::write(
                root.join(format!("Assets/Compute/reverse.{extension}")),
                bytes,
            )
            .unwrap();
        }
        eprintln!("Compute Host actual acceptance project={}", root.display());
        let pipeline = ImportPipeline::new().with_metadata_root(&root).unwrap();
        Self { root, pipeline }
    }
    pub fn cook(&self, extension: &str) -> CookedShaderModule {
        let relative = format!("Assets/Compute/reverse.{extension}");
        let identity = AssetIdentityStore::open(&self.root).unwrap();
        let request = ModuleCompileRequest {
            asset_id: identity.id_for(&relative),
            target: ShaderModuleTarget::baseline(),
            limits: ShaderModuleLimits::default(),
        };
        let cooked = self
            .pipeline
            .cook_shader_module(&self.root.join(&relative), &request)
            .unwrap();
        eprintln!(
            "Cook language={} version={:?} digest={:?} proof={:?}",
            cooked.report().language().as_str(),
            cooked.report().version(),
            cooked.report().digest(),
            cooked.report().source_proof()
        );
        cooked
    }
    pub fn record(&self, label: &str, value: &serde_json::Value) {
        std::fs::write(
            self.root.join(format!("{label}.json")),
            serde_json::to_vec_pretty(value).unwrap(),
        )
        .unwrap();
    }
}
pub(super) fn prepared(
    renderer: &mut WgpuCanvasRenderer,
    source: &CookedShaderModule,
    gain: u32,
) -> PreparedComputeProgram {
    use xor_xsl::shader_module::{
        ShaderModuleOverrideSelector, ShaderModuleOverrideValue, ShaderModuleScalarValue,
    };
    let entry = if source.report().language().as_str() == "python" {
        "reverse_words"
    } else {
        "main"
    };
    let overrides = if gain == 3 {
        vec![]
    } else {
        vec![ShaderModuleOverrideValue {
            selector: ShaderModuleOverrideSelector::Id(7),
            value: ShaderModuleScalarValue::U32(gain),
        }]
    };
    renderer
        .prepare_compute_program(
            source,
            &ComputeProgramRequest {
                entry: entry.into(),
                overrides,
            },
            &super::requests::request(19, u32::MAX),
        )
        .unwrap()
}
pub(super) fn read(
    context: &Arc<GpuContext>,
    ticket: ComputeTicket,
) -> Result<ComputeReadback, ComputeError> {
    let (send, recv) = std::sync::mpsc::sync_channel(1);
    ticket.read_async(move |result| {
        send.send(result).unwrap();
    });
    context
        .device()
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    recv.recv_timeout(Duration::from_secs(10)).unwrap()
}
pub(super) fn charges(renderer: &WgpuCanvasRenderer) -> [u64; 3] {
    [
        renderer.scene.compute_resource_budget().used_bytes(),
        renderer.scene.capture_resource_budget().used_bytes(),
        renderer.upload_pool.resource_snapshot().live_charged_bytes,
    ]
}
pub(super) fn attempts(program: &PreparedComputeProgram) -> u64 {
    program
        .owner
        .buffer_creation_attempts
        .load(std::sync::atomic::Ordering::Relaxed)
}
