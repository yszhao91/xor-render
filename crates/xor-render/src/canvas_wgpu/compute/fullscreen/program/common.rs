//! 所有作者Graphics共用的Core阶段/实际Device/布局及唯一PSO创建窗口。
use super::*;
use xor_xsl::shader_module::SpecializedShaderStage;

pub(in crate::canvas_wgpu) struct CoreGraphics {
    vs: SpecializedShaderStage,
    fs: SpecializedShaderStage,
    pub(in crate::canvas_wgpu) bindings: Vec<layout::BindingLayout>,
    pub(in crate::canvas_wgpu) pairs: layout::SamplingPairs,
    format: wgpu::TextureFormat,
}
pub(in crate::canvas_wgpu) fn compile(
    context: &xor_gpu::GpuContext,
    source: &xor_asset::shader_module_asset::CookedShaderModule,
    r: &GraphicsProgramRequest,
) -> Result<CoreGraphics, E> {
    let compiled = program::compile_cooked(source, program::available_target(context)?)?;
    let vs = specialize_shader_stage(&compiled, &r.vertex_entry, &r.overrides, Default::default())
        .map_err(|e| E::Invalid(e.to_string()))?;
    let fs = specialize_shader_stage(
        &compiled,
        &r.fragment_entry,
        &r.overrides,
        Default::default(),
    )
    .map_err(|e| E::Invalid(e.to_string()))?;
    if vs.stage() != ShaderModuleStage::Vertex || fs.stage() != ShaderModuleStage::Fragment {
        return Err(E::Invalid("图形程序要求显式VS/FS入口".into()));
    }
    let format = match r.color_format {
        crate::canvas_wgpu::compute::ComputeTextureFormat::Rgba16Float => {
            wgpu::TextureFormat::Rgba16Float
        }
        crate::canvas_wgpu::compute::ComputeTextureFormat::Rgba8Unorm => {
            wgpu::TextureFormat::Rgba8Unorm
        }
        _ => {
            return Err(E::Unsupported(
                "首图形片仅RGBA16Float/RGBA8Unorm附件".into(),
            ));
        }
    };
    let features = context.format_features(format);
    if !features.allowed_usages.contains(
        wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
    ) {
        return Err(E::Unsupported("真实格式不能作全屏附件/采样/读回".into()));
    }
    let device = context.device();
    vertex::validate(&r.vertex_layouts, &device.limits())?;
    if r.depth.is_some()
        && !context
            .format_features(wgpu::TextureFormat::Depth32Float)
            .allowed_usages
            .contains(wgpu::TextureUsages::RENDER_ATTACHMENT)
    {
        return Err(E::Unsupported("实际设备Depth32Float不能作附件".into()));
    }
    let mut bindings = layout::reflect_stage(vs.reflection(), &device.limits())?;
    for b in layout::reflect_stage(fs.reflection(), &device.limits())? {
        if let Some(a) = bindings
            .iter_mut()
            .find(|a| a.group == b.group && a.binding == b.binding)
        {
            if a.kind != b.kind || a.ty != b.ty {
                return Err(E::Invalid("VS/FS同binding声明不兼容".into()));
            }
            a.visibility |= b.visibility;
        } else {
            bindings.push(b)
        }
    }
    bindings.sort_unstable_by_key(|b| (b.group, b.binding));
    if bindings.len() > 64 {
        return Err(E::Invalid("联合stage绑定目录超过原64项".into()));
    }
    let mut pairs = layout::pairs(vs.reflection());
    pairs.extend(layout::pairs(fs.reflection()));
    pairs.sort_unstable();
    pairs.dedup();
    Ok(CoreGraphics {
        vs,
        fs,
        bindings,
        pairs,
        format,
    })
}
pub(in crate::canvas_wgpu) async fn finish(
    scene: &mut crate::canvas_wgpu::scene::SceneRenderer,
    context: Arc<xor_gpu::GpuContext>,
    r: &GraphicsProgramRequest,
    core: CoreGraphics,
) -> Result<PreparedGraphicsProgram, E> {
    let CoreGraphics {
        vs,
        fs,
        bindings,
        pairs,
        format,
    } = core;
    let device = context.device();
    // 首片无可写storage side effect；普通Compute仍保原权限和算法。
    if bindings.iter().any(|b| {
        matches!(
            b.ty,
            Some(wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only: false },
                ..
            }) | Some(wgpu::BindingType::StorageTexture { .. })
        )
    }) {
        return Err(E::Unsupported("首全屏片仅只读Shader资源".into()));
    }
    let layout_signature = layout::signature(&bindings)?;
    let mut h = Sha256::new();
    h.update(b"xor-author-graphics-pso/2");
    h.update(vs.digest());
    h.update(fs.digest());
    h.update(layout_signature);
    h.update([u8::from(format == wgpu::TextureFormat::Rgba16Float)]);
    vertex::hash_state(&mut h, r);
    let digest = h.finalize().into();
    let capacity = scene.reserve_compute_program()?;
    let started = Instant::now();
    let created = checked_program_creation_async(device, "author graphics program", || {
        super::pipeline::create(device, vs, fs, &bindings, r, format)
    })
    .await
    .map_err(E::from)
    .and_then(std::convert::identity)
    .and_then(|created| {
        context
            .ensure_available()
            .map_err(crate::canvas_wgpu::CanvasRenderError::GpuDeviceLost)?;
        Ok(created)
    });
    let elapsed = started.elapsed().as_nanos().min(u64::MAX as u128) as u64;
    scene.observe_compute_program(elapsed, created.is_err());
    let (layouts, pipeline) = created?;
    Ok(PreparedFullscreenProgram {
        owner: Arc::new(GraphicsOwner {
            context,
            pipeline,
            layouts,
            bindings,
            sampling_pairs: pairs,
            format: r.color_format,
            digest,
            layout_signature,
            vertex_layouts: r.vertex_layouts.clone(),
            depth: r.depth,
            _capacity: capacity,
        }),
    })
}
