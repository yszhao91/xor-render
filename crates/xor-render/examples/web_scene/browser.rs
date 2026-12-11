//! 持久浏览器 Surface；不使用原生轮询、不假设 Web 支持所有原生可选特性。
use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

#[path = "browser_creation.rs"]
mod creation;

#[wasm_bindgen]
pub struct BrowserScene {
    demo: super::host::Demo,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    render_format: wgpu::TextureFormat,
    target: Option<wgpu::Texture>,
    blit: xor_gpu::GpuTextureBlit,
    configured: bool,
}

/// 创建与给定 Canvas 绑定的真实 WebGPU 渲染器；无 WebGPU 或能力不足会拒绝 Promise。
#[wasm_bindgen]
pub async fn create_scene(canvas: HtmlCanvasElement) -> Result<BrowserScene, JsValue> {
    create_scene_with_aa(canvas, true, false, true).await
}

/// 显式选择Tone后FXAA、几何高光过滤和完整逐样本着色；保持4×附件，不改作者材质。
/// 质量配置在创建时固定；重复render复用同一设备，不为相机更新重建管线。
#[wasm_bindgen]
pub async fn create_scene_with_aa(
    canvas: HtmlCanvasElement,
    fxaa: bool,
    geometric_aa: bool,
    sample_shading: bool,
) -> Result<BrowserScene, JsValue> {
    creation::create(
        canvas,
        super::host::quality::config(fxaa, geometric_aa, sample_shading),
    )
    .await
}

/// 比较专用的显式共同质量；关闭Bloom/FXAA，只在阴影案例启用原Low阴影。
#[wasm_bindgen]
pub async fn create_comparison_scene(
    canvas: HtmlCanvasElement,
    shadows: bool,
) -> Result<BrowserScene, JsValue> {
    let mut config = super::host::quality::config(false, false, false);
    config.bloom.enabled = false;
    config.shadow_quality = if shadows {
        xor_render::production::ShadowQuality::Low
    } else {
        xor_render::production::ShadowQuality::Disabled
    };
    creation::create(canvas, config).await
}

/// 比较宿主的纯CPU相机投影；复用原SceneConfig，target_y使用m，不创建GPU设备。
#[wasm_bindgen]
pub fn comparison_camera(
    values: &[f32],
    width: u32,
    height: u32,
    target_y: f32,
) -> Result<String, JsValue> {
    if width == 0 || height == 0 || !target_y.is_finite() {
        return Err(js("相机尺寸/米制目标高程非法"));
    }
    let config = super::scene::SceneConfig::checked(values, "shaded").map_err(js)?;
    let mut request = config.request(width, height);
    let camera = &mut request
        .view_camera
        .as_mut()
        .ok_or_else(|| js("缺相机"))?
        .camera;
    let target = camera.target.as_mut().ok_or_else(|| js("缺目标点"))?;
    camera.position[1] += target_y - target[1];
    target[1] = target_y;
    serde_json::to_string(camera).map_err(js)
}

#[wasm_bindgen]
impl BrowserScene {
    /// 仅在切换/退出宿主时排空已提交工作；连续渲染不逐帧等待GPU。
    pub async fn wait_for_idle(&mut self) -> Result<(), JsValue> {
        self.demo
            .context
            .wait_for_submitted_work()
            .await
            .map_err(js)
    }
    /// 明确关闭环境照明，或恢复原Preview/已加载HDR；不改作者灯或另造环境资源。
    pub fn set_environment_enabled(&mut self, enabled: bool) -> Result<(), JsValue> {
        self.demo.set_environment_enabled(enabled).map_err(js)
    }
    /// 更新下一帧配置，不触发绘制。10 个 f32 的顺序与范围见 SceneConfig::checked。
    /// 调用者须等待 render Promise 结束后再配置；无效值不会修改原场景。
    pub fn configure(&mut self, parameters: &[f32], display_style: &str) -> Result<(), JsValue> {
        let config = super::scene::SceneConfig::checked(parameters, display_style).map_err(js)?;
        self.demo.configure(config).map_err(js)
    }

    /// 显示米制网格/XYZ轴；只影响展示快照，不进入模型作者、选择或投影阴影。
    pub fn set_helpers(&mut self, grid: bool, axes: bool) -> Result<(), JsValue> {
        self.demo.set_helpers(grid, axes).map_err(js)
    }

    /// 只接收HDR原字节；复用原资产导入和Renderer目录，不在JS里处理辐射值。
    pub fn load_environment(&mut self, bytes: &[u8]) -> Result<(), JsValue> {
        self.demo.load_environment(bytes).map_err(js)
    }

    /// 原Owner静态模型payload；错误保留上次来源，重绘不重复导入或解码。
    pub fn load_model(&mut self, bytes: &[u8]) -> Result<String, JsValue> {
        serde_json::to_string(&self.demo.load_model(bytes).map_err(js)?).map_err(js)
    }

    /// lab保留原XSL基础体，model使用已验证的作者材质；无模型时明确拒绝。
    pub fn select_scene(&mut self, scene: &str) -> Result<(), JsValue> {
        self.demo.select_scene(scene).map_err(js)
    }

    /// Python XSL经原编译器产物进入真实表面/PSO链；错误保留上一作者程序。
    pub fn apply_xsl(&mut self, source: &str) -> Result<String, JsValue> {
        let receipt = self.demo.apply_xsl(source).map_err(js)?;
        serde_json::to_string(&receipt).map_err(js)
    }

    /// 仅切换材质对照的被比较项，保留同场景、灯光和相机。
    pub fn set_material_comparison(&mut self, enabled: bool) -> Result<(), JsValue> {
        self.demo.set_comparison(enabled).map_err(js)
    }
    /// 原作者资产的实际材质参数、来源与标尺；不从页面预设猜测GPU输入。
    pub fn material_report(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.demo.material_report()).map_err(js)
    }

    /// 灯光示例只投影原CanvasSceneLight，范围m、聚光半角度；强度沿原相对标尺。
    pub fn configure_lighting(
        &mut self,
        values: &[f32],
        enabled: bool,
        shadows: bool,
    ) -> Result<(), JsValue> {
        self.demo
            .configure_lighting(values, enabled, shadows)
            .map_err(js)
    }
    /// 原Owner热更新曝光/Bloom/色调映射，不重新创建设备或Renderer。
    pub fn configure_post(
        &mut self,
        values: &[f32],
        operator: &str,
        enabled: bool,
    ) -> Result<(), JsValue> {
        self.demo
            .configure_post(values, operator, enabled)
            .map_err(js)
    }
    /// 当前真实场景灯及后处理参数，不是页面预设推断。
    pub fn lighting_report(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.demo.lighting_report()).map_err(js)
    }
    pub fn diagnostics(&self) -> Result<String, JsValue> {
        self.demo.diagnostics_json().map_err(js)
    }

    /// 返回本次实际申请的设备能力；不把适配器可选能力当成已启用功能。
    pub fn capabilities(&self) -> String {
        let device = self.demo.context.device();
        let limits = device.limits();
        let adapter = self.demo.context.adapter().get_info();
        format!(
            "实际适配器: {} / vendor 0x{:04x} / {:?}\n后端: {:?}\n颜色附件: {:?}\n已启用设备特性: {:?}\n最大二维纹理: {} px\n每阶段采样纹理: {}\n每阶段采样器: {}\n线框: 原 renderer 兼容性边线，不要求 POLYGON_MODE_LINE\n场景单位: 米；方向光: lx（原 renderer 以 10 000 lx 归一化直接光）",
            if adapter.name.is_empty() {
                "浏览器未提供型号"
            } else {
                &adapter.name
            },
            adapter.vendor,
            adapter.device_type,
            adapter.backend,
            self.render_format,
            device.features(),
            limits.max_texture_dimension_2d,
            limits.max_sampled_textures_per_shader_stage,
            limits.max_samplers_per_shader_stage,
        )
    }

    /// 当前实际Device允许的二维附件边长，供CSS/DPR边界等比适配。
    pub fn max_texture_dimension_2d(&self) -> u32 {
        self.demo.context.device().limits().max_texture_dimension_2d
    }

    /// 物理像素尺寸，不能并行调用。保留 renderer/资源，重新绘制不会重建整套设备。
    pub async fn render(&mut self, width: u32, height: u32) -> Result<(), JsValue> {
        let limit = self.demo.context.device().limits().max_texture_dimension_2d;
        if width == 0 || height == 0 || width > limit || height > limit {
            return Err(js("Canvas 物理像素尺寸为零或超出真实设备上限"));
        }
        if !self.configured || self.config.width != width || self.config.height != height {
            self.configured = false;
            self.config.width = width;
            self.config.height = height;
            let scope = xor_gpu::GpuErrorScope::begin(self.demo.context.device());
            self.surface
                .configure(self.demo.context.device(), &self.config);
            scope.finish().await.map_err(js)?;
            self.configured = true;
        }
        // 持有自己创建的目标跨 await；浏览器当前画布纹理会在事件回合结束时过期。
        let extent = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        if self
            .target
            .as_ref()
            .is_none_or(|target| target.size() != extent)
        {
            self.target = Some(self.demo.context.device().create_texture(
                &wgpu::TextureDescriptor {
                    label: Some("Xor public asynchronous Web frame"),
                    size: extent,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: self.render_format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
            ));
        }
        let target = self.target.as_ref().expect("目标已按尺寸准备");
        let view = target.create_view(&Default::default());
        let surface = &self.surface;
        let blit = &self.blit;
        let format = self.render_format;
        let output = self
            .demo
            .draw_with(&view, width, height, |encoder| {
                let output = match surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(value)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(value) => value,
                    other => return Err(format!("WebGPU Surface 未取得帧：{other:?}")),
                };
                let presented = output.texture.create_view(&wgpu::TextureViewDescriptor {
                    format: Some(format),
                    ..Default::default()
                });
                blit.encode(encoder, &view, &presented);
                Ok(output)
            })
            .await;
        let output = match output {
            Ok(output) => output,
            Err(error) => {
                // 原错误继续返回；下次明确重配置，不能把失效Surface当可复用目标。
                self.configured = false;
                return Err(js(error));
            }
        };
        output.present();
        self.demo.wait_for_preparation().await.map_err(js)?;
        Ok(())
    }
}

fn js(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}
