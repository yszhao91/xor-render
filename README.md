# xor-render

[中文](crates/xor-render/README.md) · [English](crates/xor-render/README.en.md)

Rust 场景渲染合同与 wgpu 实现。宿主提供作者场景、资产和输出目标，Renderer 负责资源准备、绘制与共同帧参与；不要求引入 Xor 编辑器或 UI。

[源码：yszhao91/xor-render](https://github.com/yszhao91/xor-render) · [原生最小场景](crates/xor-render/examples/minimal_scene/README.md) · [原生九灯性能测试](crates/xor-render/examples/native_scene_benchmark/README.md) · [WebGPU 示例](crates/xor-render/examples/web_scene/README.md) · [第三方声明](crates/xor-render/THIRD_PARTY_NOTICES.md)

**当前为 0.1 实验阶段。** Rust/WASM 接入按具体路径逐项验收，没有稳定 API、全平台性能、3A 画质或 crates.io 发布承诺。在线演示地址为 [yszhao91.github.io/xor-render/](https://yszhao91.github.io/xor-render/)，各提交的构建和部署结果见仓库 Actions；真实浏览器范围及限制单列如下。

[7组实时对比demo](https://yszhao91.github.io/xor-render/demos/comparison/) · [Web / three.js 与 App / UE 实测报告、全部场景截图](https://yszhao91.github.io/xor-render/demos/comparison/report.html) · [方法与边界](crates/xor-render/examples/web_scene/comparison/README.md)

## 能力目录与职责

`xor-render` 是综合渲染引擎的公开门面与当前生产实现，独立仓库是多包 workspace。基本场景也必须验证正确性、画质和实际帧时；模块数量不能证明性能或成熟度。各Owner需要在同一真实链上接受验证。

| 所属包 / 唯一Owner | 管理对象与边界 |
| --- | --- |
| RCMG | 共享数学、几何、空间组织与算法；渲染器直接消费原数据合同，不复制BVH/求交内核 |
| `xor-gpu` | 设备、队列、共同帧、错误作用域、异步执行与失效身份 |
| `xor-xsl` | Python XSL / 原生WGSL到统一IR、类型/资源反射、编译指纹与Shader产物；Rust/TS前端不因接口预留就算完成 |
| `xor-asset` | 材质/纹理/模型/HDR导入、Cook、Ready程序与版本身份 |
| `xor-job` | CPU任务执行，不由每个渲染功能另建线程池 |
| `xor-render::canvas_wgpu` | 按场景需求准备真实PSO、预算与候选发布、资产驻留、场景Pass与输出 |
| `xor-render::production` | 宿主配置、设备能力、资源与程序诊断；未知或未记录必须显式保留 |
| `xor-ui` / 应用宿主 | 提供视口与编辑器交互；引擎不反向依赖UI或App |

生产PSO链为：作者源码 → 统一IR/产物 → 材质资产 → 设备/布局合同 → 需求目录 → 预算内候选 → GPU校验 → 发布 → 共同帧消费 → 安全退役。Shader产物缓存、设备内PSO复用和驱动管线缓存属于不同阶段。历史`ShaderCache`仅是CPU源码记录，不是生产GPU编译缓存；wgpu 29的原生`PipelineCache`只在Vulkan实现，不可据此宣传WebGPU磁盘缓存。

内建基础材质在五个基础贴图槽均无资源、且不使用专用作者/地形/扩展资源族时，可沿原Main程序目录跳过无用的纹理采样与法线贴图框架。它保留Storage参数行中的Alpha、环境、调试、灯光及原采样质量。非完整逐样本模式只对无IOR/Specular声明（包含空纹理扩展容器）的默认光学批次进一步裁剪；扩展声明变化走原Full准入，扩展内数值变化保持Delta，资源绑定与网格仍共享。完整逐样本保留原无贴图运行时光学Shader；同次预算没有余量时继续通用路径。该专门化不等于完整性能已达标，稳定帧的PSO复用也不代表Shader执行成本已经足够低。

本轮公开演示接通原HDR导入、IBL、Python XSL、PBR与Scene程序诊断；它的目标是让这些Owner的衔接可以操作、观察与复验，而非另写一套演示渲染器。专业子系统后续拆包须基于实际API与寿命边界，不能靠复制代码或增加空壳crate完成。

网页新增Khronos ToyCar作者模型入口：保留涂层、织物Sheen、透射与用途纹理，并提供原GLB/CC0、离线准备和有界载荷说明；原XSL实验室仍可切换。新节点的运行与公开部署须查对应回执，不能沿用上一版基础体结果，也不代表完整材质/阴影画质或持续帧率已达标。

网页现按9组组织31个可运行案例，包含独立材质矩阵、法线/涂层/透射、共享实例、六类灯光场景及HDR曝光/Bloom/Tone对照，覆盖相机参数、几何/辅助、材质、灯光、三类XSL、PSO复用/退役及AA对照，默认持续渲染并显示实测提交FPS/帧间隔。PSO实验读取真实创建/驻留计数并恢复原画面；采样例使用原4×附件和新增内置PBR完整表面逐样本模式。相机控制器独立包仍在架构迁移阶段，网页先接通宿主拖动旋转、滚轮/双指缩放、键盘与复位，实际位姿仍交原Rust相机合同。入口、适用范围与有限画质测量见[WebGPU示例说明](crates/xor-render/examples/web_scene/README.md)。

| 入口 | 责任 | 不能由模块名称推导的结论 |
| --- | --- | --- |
| `canvas` / `canvas_scene` | 视口请求、相机、物体、灯光、材质与场景数据合同 | 数据字段存在不证明所有 GPU 效果完成 |
| `canvas_wgpu` | 实际场景资源、PSO、绘制与 GPU 帧执行 | 仍受设备限额、材质与场景合同约束 |
| `xor-gpu` | 唯一设备来源、错误作用域、共同帧提交与失效通知 | 同设备 Arc 必须真实一致，不能伪造身份 |
| Compute / Graphics / Fullscreen / Scene Post | 各自的 prepare/plan/encode 异步链 | 基础场景 Web 出图不能代替这些能力的浏览器验收 |
| `render_graph` / `render_pipeline` | 依赖组织与帧计划 | 计划或 CPU 参考不等于真实 GPU RenderPass 已执行 |
| `xor-xsl` / `xor-asset` | 统一材质编译、内存资产与导入/Cook Owner | 文件导入和浏览器 Fetch/Worker 由宿主明确接线 |

当前原生已有部分真实 GPU 图像、数据和设备失效验收；结果受 commit、后端、设备与场景限制。Xor 源码树的权威能力矩阵位于 `process/designs/PROFESSIONAL_RENDERER_CAPABILITY_MATRIX.md`，独立发行应附所选版本的摘要。没有附带证据的能力保持未验收。

2026-12-04显式设备失效回归6项通过（Intel UHD与RTX 3070 Laptop / Vulkan）：Scene四项、Compute一项及[Fullscreen一项](crates/xor-render/src/canvas_wgpu/compute/gpu_tests/fullscreen/async_loss.rs)，检查候选拒绝、原资源保留、预算退款与错误优先级。这些是受控故障合同，真实新设备恢复、图像质量和性能仍分别验收；默认忽略的GPU测试须显式执行才计结果。

## 安装、依赖与目录

2026-12-05本地有限验证：库1852项通过、491项原ignored保留；新编译器3合同、同源场景6合同及GPU完成/取消5合同通过。实际Chrome验证HDR/IBL就绪、XSL改图/非法源保旧、九组原参数/模式及复制JS后64连续提交，稳定帧可选PSO新增0。原生Vulkan也有同源出图。它们不是完整GPU测试全集、复杂模型/纹理、阴影、持续帧率或画质认证；独立CI与部署以对应Git提交为准。

需要 Rust 1.94 或以上、wgpu 29。独立仓库是 workspace：Renderer 仍在 `crates/xor-render`，公共基础库和受控依赖集中在同一仓库，RCMG 从固定 Git revision 引用。不要只复制 Renderer 子目录。

原生Linux构建参考CI的Ubuntu 24.04系统依赖；其他发行版需安装相应开发库，运行渲染还需可用的图形驱动/后端：

```sh
sudo apt-get install -y libfontconfig1-dev libwayland-dev libxkbcommon-dev
```

下列命令在**独立 xor-render 仓库根**执行；它与 Xor 开发树中的 Renderer 示例相对路径相同：

```powershell
cargo run -p xor-render --example minimal_scene --features wgpu-backend -- xor-scene.ppm
```

生成金属立方体、粗糙球体、地面和方向灯，经原真实渲染器读回 PPM。示例不下载模型，也不引用 G1/UDS 私有资源；已存在的输出不会被覆盖。场景局部长度按米解释，近平面 0.05 m、远平面 100 m；不能将示例单位暗中套给其它作者项目。

相邻应用的本地引用如下，路径基于应用目录与独立仓库相邻：

```toml
[dependencies]
xor-render = { path = "../xor-render/crates/xor-render", features = ["wgpu-backend"] }
xor-gpu = { path = "../xor-render/crates/xor-gpu" }
wgpu = "29.0"

[patch.crates-io]
naga = { path = "../xor-render/vendor/naga" }
naga_oil = { path = "../xor-render/vendor/naga_oil" }
winit = { path = "../xor-render/vendor/winit" }
```

Git 发布验收后可以使用 `git = "https://github.com/yszhao91/xor-render"` 与固定的完整 `rev`。Renderer、UI 和直接使用的公共基础库必须选**同一 xor-render revision**，各 RCMG 依赖也须同源；不要混用 Git/path 创建两份 `GpuContext` 类型。最终应用必须复制发行 `EXPORT.md` 的根 `[patch.crates-io]`，库自身的 patch 不会向上传递。导出来源见 `SOURCES.json`；没有以未发布的 crates.io 包替代这些依赖。

## Rust 最小接线

以下函数使用真实公开 API。调用者提供已有同设备上下文和匹配的输出视图格式；这里不另建 Surface：

```rust
use std::sync::Arc;
use xor_gpu::GpuContext;
use xor_render::{
    canvas_scene::{CanvasSceneObject, CanvasSceneShape, CanvasSceneSnapshot},
    canvas_wgpu::{CanvasRenderError, WgpuCanvasRenderer},
    production::ProductionRendererConfig,
};

async fn prepare_scene(
    context: &Arc<GpuContext>,
    format: wgpu::TextureFormat,
    samples: u32,
) -> Result<WgpuCanvasRenderer, CanvasRenderError> {
    let mut renderer = WgpuCanvasRenderer::try_with_context_async(
        context, format, samples, ProductionRendererConfig::default(),
    ).await?;
    let cube = CanvasSceneObject::new("cube", CanvasSceneShape::Cube);
    renderer.replace_scene(CanvasSceneSnapshot {
        objects: vec![cube],
        ..Default::default()
    });
    Ok(renderer)
}
```

这段只准备场景，尚未呈现；完整 [共享宿主](crates/xor-render/examples/minimal_scene/host.rs)展示：

1. `GpuInstance` 创建可选 Surface，`GpuContext::request_owned` 请求同来源 Adapter/Device/Queue。
2. 仅在初始化、恢复或资源变化时准备并保留 Renderer。
3. `context.create_frame_encoder` 创建共同帧，将 `WgpuCanvasAttachments` 与 `RenderCanvasRequest` 交给 `render_frame_async`。
4. 编码成功后唯一 `context.submit_frame(frame.finish())`，窗口宿主最后呈现 Surface。
5. 取消或失败丢弃整帧，不能提交半完成命令；同一个 Renderer 不并行调用。

与 xor-ui 集成时由 UI 完成第 3–4 步的宿主部分，使用其 `render_with_external_typed_async`，外部回调只编码，不再次 submit/present。

## 功能开关

| feature | 范围 |
| --- | --- |
| 默认（空） | CPU 场景、资产及帧计划合同，不默认初始化 GPU |
| `wgpu-backend` | 原 wgpu Renderer 与共享 GPU 接口 |
| `web` | 同一 Renderer 加浏览器示例 JS 边界，不建立另一渲染器 |
| `gpu-diagnostics` | 设备诊断和验收入口，不是提速或质量开关 |
| `bundled-dxc` | Xor 自有打包环境显式选择的 DXC 集成；普通外部示例无需开启 |

原生同步包装保留，等待同一异步校验核。浏览器使用 `*_async`；需要阻塞的旧同步入口在 Web 明确拒绝。异步 scope 校验完成、设备仍可用后才发布候选资源。

## WASM 与 JavaScript

Rust 浏览器应用直接调用上述 Rust API，构建目标为 `wasm32-unknown-unknown`。独立 JS 页面使用**示例的有限绑定**，不是全 Renderer 自动 JS 导出：

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.118 --locked
cargo build -p xor-render --example web_scene --features web --target wasm32-unknown-unknown
wasm-bindgen target/wasm32-unknown-unknown/debug/examples/web_scene.wasm --target web --out-dir crates/xor-render/examples/web_scene/pkg
python -m http.server 8080 --directory crates/xor-render/examples/web_scene
```

CLI 必须匹配 lock 中的版本；本候选为 0.2.118。使用实际 `CARGO_TARGET_DIR` 输出，不为每个示例另建缓存。浏览器通过 localhost/HTTPS 加载，不支持直接 `file://`；需要真实 WebGPU，无 WebGL 静默回退。

```javascript
import init, { create_scene } from "./pkg/web_scene.js";
await init();
const scene = await create_scene(document.querySelector("canvas"));
// 方位角°、俯仰°、距离m；两物体粗糙度/金属度；照度lx、太阳方位°/高度°。
scene.configure(new Float32Array([30, 20, 8, 0.25, 0.7, 0.65, 0, 1500, 45, 50]), "shaded");
console.log(scene.capabilities());
await scene.render(960, 540); // 物理像素，顺序调用；不要同时重入
```

`create_scene` 准备同一程序场景，`render` 复用资源。`configure(Float32Array10, style)` 只修改下一帧参数，不立即绘制；数量、有限值、范围或样式非法时抛异常，保留旧配置。`capabilities()` 返回本次实际启用特性/限额的说明字符串，不把适配器潜在特性当作已启用能力。

| 参数（按数组顺序） | 允许范围与单位 |
| --- | --- |
| 相机 yaw / pitch / distance | −180–180° / 5–85° / 3–20 m |
| 立方体 roughness / metallic | 各 0–1，无量纲 |
| 球体 roughness / metallic | 各 0–1，无量纲 |
| 太阳 lux / azimuth / elevation | 0–120,000 lx / −180–180° / 5–90° |

相机绕 `[0, 0.5, 0] m`；方位 0° 为 +Z、90° 为 +X，高度朝 +Y。太阳角度是天体方向，传播方向取反；直接光沿原 Renderer 的 10,000 lx 标尺。样式为 `shaded`、`wireframe`、`shaded-edges`；边线是渲染网格边，不是 CAD 拓扑边。Web 宿主为后两种检查模式选择 `Scene3D`，着色和原生默认保持 `Game`；不改变 Game 隔离编辑器线框的合同。页面支持应用、重置、重绘及显示实际 JS 调用。

**2026-12-02 本地 Chrome r4 已通过 9 组真实参数/模式交互**：相机方位、俯仰、距离，两物体材质，太阳照度、方向，以及线框、着色边线。每组实际 GPU 截图均变化，重置后截图 SHA-256 与初始值完全一致；共 22 帧仅创建一个 Adapter/Device，无页面或 GPU 错误。真实键盘越过滑条下/上界被浏览器阻止，随后合法编辑、提交与重置通过。这不等于已经从 UI 提交 NaN、未知样式或测过设备恢复。原生 **4 项配置合同已独立通过**，覆盖输入拒绝、作者参数、默认场景和视图模式选择，见 `render-controls-native.log`。

异步错误拒绝 Promise；成功表示编码/提交/呈现调用完成，不表示 GPU 空闲或画质、帧率已达标。`configure`、`capabilities` 和下一次 `render` 都须等上次 render Promise 结束。浏览器跨 await 使用自有目标，末尾通过同一 `xor-gpu` 全屏绘制传递到刚取得的 Surface，保持一次共同提交；不依赖 Canvas 的 COPY_DST。完整说明见 [WebGPU 示例](crates/xor-render/examples/web_scene/README.md)。

## 示例和验证入口

| 示例 | 内容与范围 |
| --- | --- |
| [minimal_scene](crates/xor-render/examples/minimal_scene/README.md) | 自生成 PBR 几何、相机和灯光，原生离屏回读 |
| [web_scene](crates/xor-render/examples/web_scene/README.md) | 同一程序场景；相机、PBR、灯光、三种显示模式；有限参数实验，不是材质编辑器全集 |
| [oss-asset-cook](examples/oss-asset-cook/README.md) | 独立消费者生成 PNG，实际导入并重开管线核对持久复用 |
| `production_baseline` | 开发基线入口，具体输出不替代设备质量与性能验收 |
| [pbr_showcase](crates/xor-render/examples/pbr_showcase/README.md) | 外部素材开发观察入口，须单独核对来源许可；非公共快速开始必需资源 |
| UI + Renderer | 由 xor-ui 仓库的独立消费者维护同设备接线；准备编译与真实组合出图分项验收 |

```powershell
cargo test -p xor-render --features wgpu-backend --lib
cargo check -p xor-render --features web --example web_scene --target wasm32-unknown-unknown
cargo doc -p xor-render --features wgpu-backend --no-deps --open
```

普通单测不自动包含 `#[ignore]` 的真实 GPU 验收，浏览器也须独立运行。不要写死跨设备 FPS 阈值冒充结果。原生 Windows/Vulkan/DX12 的局部证据不覆盖 macOS/Metal、Linux、移动端或所有浏览器。

Compute/Graphics 的公开 GPU 测试现在从 crate 内 [固定作者夹具](crates/xor-render/src/canvas_wgpu/compute/gpu_tests/fixtures/README.md)读取原 `reverse.xsl` / `reverse.wgsl` 字节，不再要求发行包外的 `mixed-workbench`。运行者仍须显式设置 `XOR_ACCEPTANCE_EXAMPLES_DIR` 为当前仓库可写的 `examples` 目录；夹具先落真实项目，再走原 Cook 和 Host。Fullscreen 原有作者输入也在 crate 内。源码/导出引用检查与真实 GPU 重跑分别记证，不能把资源可达当作执行通过。

2026-12-02 共享 `xor-gpu` 原生全量 **23 项通过，0 失败/跳过**，本次显式包含原 ignored GPU 合同。新增 blit 实测为 **3×2 奇数宽非对称像素**，`Rgba8Unorm` 与 `Rgba8UnormSrgb` 同格式往返的最大通道误差均为 0（Intel UHD / Vulkan）。它验证共享全屏传递的像素与颜色路径，不代表整个 Renderer 的材质/光照质量通过。Xor 原始证据目录为 `process/reviews/evidence/open-source-2026-12-02/`：`gpu-web-fixes-native.log`、`renderer-browser-r2/browser-check.json` 与新增 `renderer-browser-r4/browser-check.json`。`renderer-browser-r3` 保留线框被 Game 合同覆盖的首错和前序截图，修复仅在示例宿主中选择正确视图模式。

同日 Renderer 严格检查通过（`render-strict-final-r2.log`）；原生 `minimal_scene` 也已实际运行，通过原 GPU 读回输出 `renderer-native.ppm`。设备为 **NVIDIA GeForce RTX 3070 Laptop GPU / Vulkan，驱动 610.88**，执行原件见 `render-native-demo.log`。这证明当前有限原生路径可运行，不等于 Web/原生逐像素颜色与画质已经对照验收，也不代表持续帧率达标。

## 当前边界

- Web 设备限额和可选能力按实际 Adapter 检查；基础场景可用不能证明 Compute、Fullscreen、Scene Post、全部材质或大场景调度都已过浏览器验收。
- 原生 Naga IR 不直接提交给浏览器；材质/计算走原 XSL Owner 的 WGSL 出口，无法保持合同则拒绝。
- 文件读取、HDR 导入、持久 Cook 缓存、线程池不会自动转换成浏览器 Fetch、IndexedDB 或 Worker。内存资产与宿主 IO 分开接入。
- 使用 Cook 持久复用时，`XOR_ASSET_DEPENDENCY_LOCK` 必须指向**最终应用自己的实际 Cargo.lock**。未配置时导入仍可执行，但相关内置 Cook 不持久复用；无效配置是错误。
- Web 颜色输出、抗锯齿、设备失效/恢复和性能必须以同场景真实结果核对，不能以清屏、截图或编译成功代表成熟。
- r4 的太阳方向测试只证明光照/投影整体图像变化，没有隔离阴影输出量化质量；原生与 Web 同场景像素对照、持续负载仍须分别验证。

## 构建、预览和部署 Pages

在**独立 xor-render 仓库根**先按前文生成真实 `crates/xor-render/examples/web_scene/pkg/web_scene.js` 和 `web_scene_bg.wasm`，再生成 API 文档与站点：

```powershell
cargo doc --no-deps -p xor-render --features wgpu-backend
python scripts/build_site.py --output _site
python -m http.server 8080 --directory _site
```

`scripts/build_site.py`、`site.json` 和工作流由导出流程提供，Xor 根不是独立站点根。组装脚本**不运行 Cargo 或 wasm-bindgen**，要求真实 `pkg` 和 `target/doc/xor_render/index.html`；自定义 target 不能让该文档目录缺失。输出目录须尚不存在，重复构建可使用 `_site-next` 并相应调整服务目录。打开 `http://localhost:8080/`；场景入口为 `demos/`，API 为 `api/xor_render/`，相对资源兼容 `/xor-render/` 子路径。

独立仓库 `.github/workflows/pages.yml` 在默认分支 push 或默认分支手动运行时，构建真实 WASM/API/站点后部署；PR 只构建。管理员须在 **Settings → Pages → Source** 选择 **GitHub Actions**。每次部署状态可在仓库 Actions 核对，GPU 和真实浏览器交互独立验收。

本库已有浏览器证据覆盖前述 r4 有限场景交互。新增设备、功能或公开版本的范围按其实际结果核对；其他库的站点和测试不计入本库验收。

贡献请附 commit、后端、GPU/驱动、最小场景、原错误和测量口径；GPU 功能需真实图像/数据 oracle，不能仅增 CPU 模型。复用原 Owner 并通过受影响测试与严格 Clippy。

许可为 [MIT](crates/xor-render/LICENSE-MIT) 或 [Apache-2.0](crates/xor-render/LICENSE-APACHE)，第三方来源见 [THIRD_PARTY_NOTICES](crates/xor-render/THIRD_PARTY_NOTICES.md)。源码许可不覆盖 G1、UDS 或其它外部私有资产。
在 Xor 开发树执行构建前，先使用原 `scripts/prepare-build-storage.ps1` 对实际 target 做空间准入，保持 `CARGO_INCREMENTAL=0`，复用主线构建目录；不要为每个示例另建缓存。独立发行物的验证与 Xor 工作区验证分别记录。
