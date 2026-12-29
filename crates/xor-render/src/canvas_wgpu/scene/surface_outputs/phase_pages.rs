//! 静态材质格点的设备缓存。跨材质共享确定性的随机投影，不存导数、过滤结果或动态天气。
use super::super::SceneRenderer;
use crate::canvas_wgpu::{resource_budget::ResourceLease, CanvasRenderError};

mod immutable;
fn atlas() -> bool {
    super::super::split_light::kernel::selected().atlas
}
fn indirect() -> u64 {
    if atlas() {
        12
    } else {
        0
    }
}
fn bytes() -> u64 {
    if atlas() {
        immutable::SIZE
    } else {
        BYTES
    }
}
const BYTES: u64 = 4096 * (1 + 2 * 8 * 8) * 4;
pub(super) struct Pages {
    pub buffer: wgpu::Buffer,
    pub(super) producer: Option<immutable::Producer>,
    pub lease: ResourceLease,
}

// 仅显式对照路径使用，弱设备沿用原始同精度求值。
pub(super) fn enabled(device: &wgpu::Device) -> bool {
    // PSO 和绑定布局在同一进程冻结。不可在帧间因环境变化切换绑定。
    static REQUESTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *REQUESTED.get_or_init(|| {
        (std::env::var("XOR_RENDER_LATTICE").as_deref() == Ok("1")
            || atlas()
            || super::super::split_light::kernel::selected().pages)
            && std::env::var("XOR_RENDER_SPLIT_LIGHT").as_deref() == Ok("lean-all")
            && std::env::var("XOR_RENDER_TERRAIN_PLAN").as_deref() == Ok("static")
    }) && matches!(
        device.adapter_info().backend,
        wgpu::Backend::Vulkan | wgpu::Backend::Dx12
    ) && device.limits().max_storage_buffer_binding_size >= bytes()
        && device.limits().max_buffer_size >= bytes()
        && device.limits().max_bindings_per_bind_group >= 16
        && device.limits().max_storage_buffers_per_shader_stage >= 8
}
pub(super) fn plan(
    scene: &SceneRenderer,
    device: &wgpu::Device,
    motion: bool,
    recovery: bool,
) -> Result<Option<ResourceLease>, CanvasRenderError> {
    if !motion || (!recovery && scene.surface_outputs.pages.is_some()) || !enabled(device) {
        return Ok(None);
    }
    let error = |e| super::planning::budget_error(e, bytes() + indirect(), "地表随机格点驻留页");
    let mut reservation = scene
        .target_budget
        .reserve(bytes() + indirect())
        .map_err(error)?;
    reservation
        .lease(bytes() + indirect())
        .map(Some)
        .map_err(error)
}
pub(super) fn create(device: &wgpu::Device, lease: ResourceLease) -> Pages {
    // WebGPU 保证首次读取零值。初始化不依赖可能取消的上传命令。
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Xor immutable terrain lattice pages"),
        size: bytes(),
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let producer = atlas().then(|| immutable::Producer::new(device, &buffer));
    Pages {
        buffer,
        lease,
        producer,
    }
}
pub(super) fn entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 15,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: atlas() },
            has_dynamic_offset: false,
            min_binding_size: std::num::NonZeroU64::new(bytes()),
        },
        count: None,
    }
}
pub(super) fn link(mut src: String) -> String {
    if !src.contains("// XOR_COMPLETE_TERRAIN")
        || !src.contains("fn ag_group_sample_15(")
        || !src.contains("let ag_static=ag_static_15(")
    {
        return src;
    }
    let Some(start) = src.find("let ag_lo=ag_terrain_hash(") else {
        return src;
    };
    let last = "let tap2=ag_terrain_seeded_tap(";
    let Some(tail) = src[start..].find(last) else {
        return src;
    };
    let end = start + tail + src[start + tail..].find(';').unwrap() + 1;
    let calls = (0..3)
        .map(|i| format!("let tap{i}=ag_resident_tap(uv,tri.ids[{i}],origin,border,margin);\n"))
        .collect::<String>();
    src.replace_range(start..end, &calls);
    if atlas() {
        src.push_str(include_str!("phase_pages/lookup.wgsl"));
        #[cfg(debug_assertions)]
        eprintln!("[TerrainAtlas] binding=15 readonly bytes={}", bytes());
        return src;
    }
    let shader = include_str!("phase_pages.wgsl");
    if super::super::split_light::kernel::selected().pages {
        src.push_str(&shader.replace("const ag_two_way = false;", "const ag_two_way = true;"));
    } else {
        src.push_str(shader);
    }
    #[cfg(debug_assertions)]
    eprintln!("[TerrainPages] binding=15 pages=4096 bytes={BYTES}");
    src
}

#[cfg(test)]
pub(in crate::canvas_wgpu::scene) fn test_producer(
    device: &wgpu::Device,
    buffer: &wgpu::Buffer,
) -> impl Fn(&mut wgpu::CommandEncoder) {
    assert_eq!(buffer.size(), immutable::SIZE);
    let producer = immutable::Producer::new(device, buffer);
    move |encoder| producer.encode(encoder, &mut Default::default())
}

#[test]
fn page_shader_validates_with_asset_contract() {
    let mut src = xor_asset::terrain_substrate_shader_library();
    src.push_str(include_str!("../shaders/stable_normal.wgsl"));
    src.push_str("struct AuthorSurface { connected:u32, normal:vec3<f32> }\n");
    src.push_str(include_str!("../material_programs/source/terrain.wgsl"));
    src.push_str(include_str!(
        "../material_programs/source/terrain/stochastic.wgsl"
    ));
    for shader in [
        include_str!("phase_pages.wgsl"),
        include_str!("phase_pages/lookup.wgsl"),
    ] {
        let mut src = src.clone();
        src.push_str(shader);
        src.push_str("@fragment fn probe()->@location(0) vec4f {let a=ag_resident_tap(vec2f(0.0),vec2i(-1,0),vec2f(0.0),0.0,vec2f(0.1));return vec4f(a.coordinate,0.0,1.0);}");
        let m = wgpu::naga::front::wgsl::parse_str(&src)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&src)));
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&m)
        .unwrap();
    }
}
