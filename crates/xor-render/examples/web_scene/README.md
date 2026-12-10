# xor-render 浏览器 WebGPU 场景

默认打开 **Khronos ToyCar真实模型**：三个作者材质、八个用途纹理及108,936个源三角形，包含涂层车漆、织物Sheen与玻璃透射。通过左侧“展示场景”切换到原程序立方体/球体和Python XSL实验室，或使用`?scene=lab`直接进入。两者均交给原 `WgpuCanvasRenderer`，共享一个设备、HDR与生产PSO链，不另建演示渲染器。

模型保留原材质，XSL实验室支持修改源码、编译并观察画面，语法错误保留上次程序。页面显示真实生产诊断、PSO预算/本帧创建数与实际提交帧数。[模型原件、完整来源与离线准备](assets/model/README.md)及[HDR来源](assets/README.md)均保留原字节与CC0许可。

## 按能力浏览

左侧目录由`catalog.json`组织，9组31个独立URL；各例复用同一真实WASM/Renderer，带输入、用途、API和验收边界。`?example=pso-reuse`直接打开PSO实验。

| 分组 | 可执行案例 |
| --- | --- |
| 相机参数 | 轨道方位、俯仰、米制距离 |
| 实例化与可见性 | 64 / 1024个共享网格方块 |
| 几何与辅助 | 基础体、真实三角线框、网格/XYZ轴 |
| 材质与模型 | ToyCar作者材质、金属度/粗糙度 |
| 灯光与环境 | HDR间接光、太阳照度/方向 |
| XSL表面程序 | 世界条纹、UV棋盘、世界法线着色 |
| PSO | 新变体、热帧/参数复用、退役后重新准备 |
| 采样与后处理 | 4×覆盖、覆盖+FXAA、完整表面逐样本+FXAA |

PSO实验实际替换XSL并读生产计数。同程序热帧与只改roughness应不新增PSO；本例替换全部渲染引用，旧程序从渲染目录退役，恢复它会重新准备。资产Arc仍存活不代表渲染可达或PSO驻留。实验结束恢复原源码、参数和画面，不维护第二份PSO缓存；这些数字不包含全部基础管线，也不表示驱动磁盘缓存命中。

网页现在支持画布拖动旋转、滚轮缩放、双击复位、触控单指旋转/双指缩放，聚焦画布后支持方向键、＋/－与Home；仅画布消费这些事件，导航保留未应用的材质/灯光编辑。距离范围扩展为0.2–80m，沿原Rust参数准入及100m远平面。该实现是浏览器宿主到原SceneConfig的输入适配，位姿/投影仍由原Rust计算。计划将轨道/平移/飞行、焦点/捕获、快捷键会话作为同工作区的独立`xor-render-controls`包，宿主提供DOM/窗口事件，Renderer消费原相机/View合同，通用数学归RCMG。独立控制器包尚未实现/发行；现有RCMG投影与Renderer的深度约定、作者相机真值和DPR输入尺度须先统一，不能直接复制现有私有导航数学。

## 材质测试场

独立场景使用原材质/BSDF，不套实验室XSL。所有球共用96×64细分网格Arc，单位m：

- `?example=material-matrix`：6×6金属度/粗糙度，横向粗糙度0→1，纵向金属度0→1；半径0.5m，中心间距1.35m。
- `?example=material-normal`：同一ToyCar原法线槽、原mip/UV/采样；上排强度0，下排0.5/1/2。来源只冷解码一次。
- `?example=material-coat`：同基底、涂层0/1，独立涂层粗糙度0.08；基底粗糙度0.15/0.45/0.8。
- `?example=material-transmission`：同背景、Alpha=1、IOR=1.5、透射0/1；三列粗糙度0.05/0.2/0.45。只验证薄表面，不代表完整体积/焦散。

成对场景上排基准、下排被比较材质；开关只改变下排特性，不移动相机/几何或改变灯光。页面数值表和来源收据来自Rust当前实际作者资产。参数式相机、原模型/XSL/PSO入口继续保留；鼠标导航包仍未交付。

原生同源入口：`cargo run -p xor-render --features wgpu-backend --example minimal_scene -- fresh.ppm --board material-matrix`；将名称改为`material-coat`或`material-transmission`可观察其它对照，`material-normal`后必须附原Owner模型payload路径。输出文件须尚不存在，不能把缺纹理的球当法线演示。

## 模型准备、复用和单位

生产`ModelImporter::import_with_source_proof`在原生离线导入GLB、生成语义mip并编码原Owner载荷；网页只做有界下载、gzip传输解压和SHA-256核验，再由原WASM `decode_model_payload`与`model_bundle`映射。没有另起模型协议或在JS中重写材质。原GLB 5,422,412字节，原载荷41,403,158字节，gzip传输7,473,700字节。示例限制编码/载荷64MiB、Owner工作集256MiB；它们不是全库最大能力或实测VRAM/RSS。

仅将完整模型整体等比展示为最大范围2m、居中到原点，原顶点、单位、节点变换、材质和mip不改写。相机看向`[0,0,0] m`；实验室看向`[0,0.5,0] m`。RCMG `Box3<f64>`负责真实边界，展示适配不再维护一份包围盒算法。

同一载荷只冷解码一次；转动相机复用原顶点、索引、纹理Arc及原GPU资源。`diagnostics().model.decoded_payloads`、`frame.uploaded_vertex_bytes/index_bytes`和`frame.scene_programs.frame_created_pipelines`可观察实际行为。切回模型保留CPU来源；GPU资源是否重装遵守原驻留策略，不能把CPU复用宣传为无限GPU缓存。

新载荷的完整复现命令见模型README；原生使用同一模型/材质投影与宿主：

```sh
cargo run -p xor-render --features wgpu-backend --example prepare_model -- path/to/ToyCar.glb fresh-model.payload > fresh-receipt.json
cargo run -p xor-render --features wgpu-backend --example minimal_scene -- fresh-model.ppm --model fresh-model.payload
```

所有输出须尚不存在。默认网页已随源码提供原GLB、原Owner载荷的gzip传输与配方收据，不需先运行上述冷导入。

Windows PowerShell 5.1保存收据时将`> fresh-receipt.json`换为`| Set-Content -Encoding UTF8 fresh-receipt.json`，确保JSON为UTF-8；不要使用默认UTF-16重定向结果。

这是有限集成入口；全库能力、浏览器颜色/画质、连续帧率和设备恢复仍需分别验收。本轮候选在最终回执之前不视为新的公开版本已部署。

## 如何观察特点

画布按实际CSS尺寸乘当前`devicePixelRatio`设置附件物理像素，窗口/跨屏DPR变化会串行重绘；超过当前Device的二维边长时等比缩小。媒体事件外另以250ms检查DPR标量，覆盖宿主不发事件的变化；密度未变不重绘/提交GPU帧，隐藏页跳过，销毁观察器清除计时器。自动重绘保留上次已提交参数，不应用未确认的编辑。

网页默认`SceneMsaaMode::Msaa4xSampleShading + SpatialAaMode::Fxaa`：内置PBR的世界位置、法线、UV、顶点色、切线/副切线按同一样本插值，整数身份保持flat；HDR/深度4×，resolve/Tone/FXAA后呈现，Surface仍为1×。旧`Msaa4xSampledPbr`仅UV逐样本，语义不变；新模式wire判别3，旧0/1/2不变。需要实际设备支持`MULTISAMPLED_SHADING`，不支持时显式拒绝。引擎全局默认仍Disabled，不强改用户项目。

固定ToyCar输入/相机的本机真实GPU比较中，新默认相对4×覆盖路径的车体/布料边缘RMSE分别下降34.2%/35.5%。参考为同Renderer的3840×2160图在线性显示色中积分到960×540，不是独立物理oracle。几何法线粗糙度预设对此输入反而更差，保持关闭。逐样本着色增加片元工作量，持续帧时未测；仍有细节锯齿，不代表时序AA、全部XSL程序、高光或材质/照明品质已解决。可用`?scene=model&aa=coverage`、`aa=fxaa`、`aa=sampled-fxaa`同输入比较；`create_scene_with_aa`提供实验开关。

“场景辅助物”可分别打开0.5m间距网格和1m长XYZ轴，点击应用参数生效。公共Rust接口位于`canvas_scene`：`CanvasGridHelper::objects`、`canvas_axes_helper`和`canvas_bounds_helper`；后者直接接收RCMG的世界坐标AABB，支持体积/平面/线段退化边框。辅助条宽度按m表达，参与普通材质深度测试；`DisplayHelper`角色不允许拾取/表面查询，生成物关闭投影阴影。它们不写入模型资产或作者数据，不代表完整编辑器工具已齐备。

1. 首次进入加载真实模型与HDR，并等待当前材质需要的派生资源就绪；Sheen同时要求Charlie环境与能量表。实际卷积可能跨多个提交帧，基础HDR ready不能替代所有材质就绪。操作数与帧数分开显示。
2. 选择不同粗糙度、金属度与相机角度，观察反射；光源照度用lx，空间长度用m。
3. 编辑`studio.xsl`中的条纹频率或颜色，编译并应用；编译收据来自原XSL Owner，实际GPU准备另见Scene程序诊断。
4. 相同输入再次应用/重绘，检查本帧新增PSO为0和累计准备数稳定。该计数不包含全部基础/环境管线，也不是显卡驱动缓存命中率。
5. 故意写坏XSL，确认候选被拒绝、原画面保留；修正后可继续。合法输入的GPU错误必须修复，不能用候选拒绝掩盖。

`await render()`表示本次编码/提交/呈现流程结束，不表示GPU已完成。持续绘制按真实`requestAnimationFrame`节奏推进；连续离屏提交遇到原8帧上传背压时，本例宿主等待同一`GpuContext`此前提交工作的完成通知，再重试一次。它不保留未提交帧，不扩大额度，不在每帧强制等待，也不吞掉其它错误。低层调用者若保留未提交帧，仍须自行提交或丢弃，不能用等待GPU解决未提交资源占用。

冷环境派生未就绪时，宿主另外等待同一队列的真实完成通知，让下一准备帧消费结果，避免用64个空转帧耗尽准备上限；`preparation_queue_waits`与上传背压`host_queue_waits`分开记录。就绪后不再做这种冷等待；它不是持续帧的GPU计时或性能达标证明。

在原生以同一作者输入出图：`cargo run -p xor-render --features wgpu-backend --example minimal_scene -- output.ppm --studio`。文件必须尚不存在；原默认无`--studio`的最小场景仍可独立运行。原生与网页共用`StudioInputs`、HDR导入、XSL、材质与Renderer，不复制渲染内核。

## 构建和运行

需要 Rust 1.94+、WASM target、与 lock 匹配的 wasm-bindgen CLI（本候选 0.2.118）。从**独立 xor-render 仓库根**或 **Xor 根**执行，相对路径相同：

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.118 --locked
cargo build -p xor-render --example web_scene --target wasm32-unknown-unknown --features web
wasm-bindgen target/wasm32-unknown-unknown/debug/examples/web_scene.wasm --target web --out-dir crates/xor-render/examples/web_scene/pkg
python -m http.server 8080 --directory crates/xor-render/examples/web_scene
```

如果设置 `CARGO_TARGET_DIR`，wasm-bindgen 输入使用实际目录；不要为示例新建重复缓存。Xor 开发树内先通过原空间准入，保持 `CARGO_INCREMENTAL=0`。若选择 release，两条构建/输入路径必须一致。

打开 localhost，远端需要 HTTPS 和可用 WebGPU；不能使用 `file://`。页面不需要 npm；生成的 `pkg` 是构建制品，不手工维护。

## JavaScript 调用

HTML 中提供 `<canvas width="960" height="540"></canvas>`，经 HTTP 加载的模块可直接使用：

```javascript
import init, { create_scene } from "./pkg/web_scene.js";
import { syncViewport } from "./viewport.mjs";
await init();
const canvas = document.querySelector("canvas");
canvas.style.width = "min(100%, 960px)"; canvas.style.height = "auto"; canvas.style.aspectRatio = "16/9";
const scene = await create_scene(canvas);
syncViewport(canvas, scene.max_texture_dimension_2d());
scene.set_helpers(true, true);
scene.configure(new Float32Array([30, 20, 8, 0.25, 0.7, 0.65, 0, 1500, 45, 50]), "shaded");
console.log(scene.capabilities());
await scene.render(canvas.width, canvas.height);
```

- `create_scene(canvas)` 异步请求真实设备并准备场景；失败拒绝 Promise。
- `configure(parameters, style)` 为同步有限绑定：要求恰好 10 个有限 f32、下表范围和合法样式，否则抛异常且不修改旧配置；成功不立即绘制。
- `capabilities()` 返回说明字符串，列本次真实后端、颜色格式、已启用设备特性/限额；不是可选特性全集或功能验收结论。
- `render(width, height)` 的单位是附件物理像素，拒绝零尺寸和超设备上限尺寸；必须串行，不能同一个对象重入。
- `max_texture_dimension_2d()`返回当前Device实际附件边长上限；`set_helpers(grid, axes)`只更新辅助物快照，下一次`render`显示。
- `render` 成功表示本次编码/提交/呈现调用完成，不表示 GPU 空闲、画质通过或帧率达标。
- 这是示例绑定，不是完整 Renderer 的 JS API；其它渲染能力由 Rust/WASM 宿主使用公开 Rust 接口接线。

上述方法共享一个对象；上次 `render` Promise 完成前不能配置、查询或重绘。跨事件等待期间使用自有纹理，帧末同步取得 Surface，交原 `xor-gpu::GpuTextureBlit` 全屏绘制并统一提交、呈现，不依赖浏览器 Surface 的 COPY_DST。

## 参数与页面覆盖

数组顺序固定，范围含两端：

| 索引 | 参数 | 范围 |
| --- | --- | --- |
| 0 | 相机方位 yaw | −180–180° |
| 1 | 相机俯仰 pitch | 5–85° |
| 2 | 相机距离 | 3–20 m |
| 3 / 4 | 立方体粗糙度 / 金属度 | 各 0–1 |
| 5 / 6 | 球体粗糙度 / 金属度 | 各 0–1 |
| 7 | 太阳照度 | 0–120,000 lx |
| 8 | 太阳方位 | −180–180° |
| 9 | 太阳高度 | 5–90° |

模型相机看向原点，实验室相机看向`[0,0.5,0] m`；方位0°为+Z、90°为+X，高度朝+Y。模型模式保留作者材质，隐藏立方体/球体参数与XSL控件；`apply_xsl`在模型模式明确拒绝，避免接受源码却不生效。太阳参数表示天空位置，灯光传播向量取反。原Renderer以10,000 lx归一化直接光，曝光保持原示例；不是摄影测光认证。

`style` 为 `shaded`、`wireframe`、`shaded-edges`。后两者显示原渲染网格边线，不应解读为 CAD 几何面边界；Web 宿主请求 `Scene3D` 视图以使用这些检查模式。着色和原生默认仍请求 `Game`，保留游戏视图不受编辑器全局线框影响的原合同。页面用滑条编辑后点“应用参数”，也可重置或重绘；显示实际已提交 JS 调用和设备能力。耗时是整个异步调用耗时，不是 GPU 帧时或 FPS。

[index.html](index.html)捕获错误并显示，失败后旧画面不算新参数成功。Canvas 的尺寸与传入尺寸须一致；CSS 尺寸和物理像素不同。**2026-12-02 的本地 Chrome r4 已通过以下实际交互**，不以页面成功文字代替 GPU 截图证据：

| 验收组 | 实际结果 |
| --- | --- |
| 相机 yaw / pitch / distance（3 组） | 真实键盘改滑条、应用后各自 GPU 图像变化 |
| 立方体、球体粗糙度/金属度（2 组） | 各物体组合材质调整后图像变化；不等同两参数各自独立画质认证 |
| 太阳照度、方向（2 组） | 图像变化；方向组包含方位与高度，不单独量化阴影输出 |
| 线框、着色边线（2 组） | 真实模式切换，均与着色初始图像不同 |
| 每组重置 | 恢复 10 个输入与着色模式，截图 SHA-256 与初始图完全一致 |
| 滑条边界拒绝后恢复 | Home→ArrowLeft 保持 0、End→ArrowRight 保持 1；未应用时画面不变，再合法编辑/应用/重置通过 |

共 22 次真实提交只观察到一个 Adapter 和一个 Device，页面错误、GPU 错误和设备丢失均为 0。输入测试没有改写页面成功状态，也没有修改滑条约束来制造非法输入。范围控件本身阻止越界，不能称为 UI 已提交 NaN 后捕获 Rust 异常；该入口另由配置合同测试覆盖。

原生可执行 4 项配置合同（无需 GPU），检查输入范围、实际材质/太阳/相机数据、原生默认值和三种模式的请求 profile：

```powershell
cargo test -p xor-render --features wgpu-backend --example minimal_scene controls_tests
```

2026-12-02 这 **4 项原生配置合同全部通过，0 失败/忽略**，原件为 `process/reviews/evidence/open-source-2026-12-02/render-controls-native.log`。这些 CPU 合同不证明浏览器画面正确；浏览器 r4 使用独立真实 GPU 截图。原生/Web 同场景像素对照仍未由两者覆盖。

## 验收内容

1. 先检查原控制台错误；初始化或 Surface 失败不能按“浏览器不支持”跳过后计成功。
2. 必须看见三种物体和材质，核对深度遮挡、法线和灯光，只有清屏不算出图。
3. 对照原生相同场景/相机/尺寸核对颜色；不同后端不要求未经论证的逐字节一致。
4. 单独检查重绘、非法尺寸拒绝、错误后重试和宿主资源寿命。
5. Compute/Fullscreen、Scene Post、全部作者材质、设备恢复和大场景性能不计入本页完成范围。

2026-12-02 的 `renderer-browser-r4` 原件记录 Windows / Chrome 158.0.8127.37 上述 9 组交互、重置与边界恢复。它是有限场景出图和参数行为证据，不是完整材质、光照或持续帧率认证。共享 `xor-gpu` 原生 23 项测试（含原 ignored GPU 合同）全过；其 blit 的 3×2 奇数宽非对称像素在 `Rgba8Unorm` 和 `Rgba8UnormSrgb` 同格式传递中，最大通道误差均为 0（Intel UHD / Vulkan）。原件位于 Xor 的 `process/reviews/evidence/open-source-2026-12-02/`：`renderer-browser-r4/browser-check.json`、相邻 PNG、`gpu-web-fixes-native.log`；r2 基础出图和 r3 线框首错证据均保留。

同目录 `render-strict-final-r2.log` 记录 Renderer 严格检查通过；`render-native-demo.log` 记录原生同源程序场景在 **RTX 3070 Laptop / Vulkan（驱动 610.88）** 实际运行并输出 `renderer-native.ppm`。这些是独立的编译/执行证据，不等同 Web 与原生逐像素或画质一致性验收。

Xor 开发树复验使用已有 Chrome/Playwright 和已生成的 WASM，不运行 Cargo、不安装依赖；输出选新目录以保留原件：

```powershell
node scripts/oss_release/browser_check.mjs --serve --only renderer --port 8798 --output process/reviews/evidence/open-source-2026-12-02/renderer-browser-next
```

独立发行物是否包含该开发树验收工具须另查导出清单；不以本地 r4 代替独立发行构建和公网部署验证。

## GitHub Pages

公开入口为[yszhao91.github.io/xor-render/](https://yszhao91.github.io/xor-render/)，演示位于`demos/`。2026-12-04已完成旧有限场景的部署与浏览器验证；本轮HDR/XSL/PSO升级须另查对应提交的制品和运行回执。独立仓库先生成真实`pkg`，执行`cargo doc --no-deps -p xor-render --features wgpu-backend`，再用`python scripts/build_site.py --output _site`组装。组装不运行Cargo，要求真实Rustdoc，输出目录必须尚不存在。

默认分支`.github/workflows/pages.yml`成功后部署，PR只构建；Pages Source使用GitHub Actions。构建、上传和浏览器实际显示分别核验；历史公开部署不能证明本轮新材质已在WebGPU通过，更不能推定全库能力完成。

## 共享网格实例化（2026-12-10）

`?example=instances-64`和`?example=instances-1024`进入8×8与32×32方块场景。每个方块边长1m、中心间距1.5m，实际占地11.5×11.5m或47.5×47.5m。只有一个24顶点/36索引网格和一份PBR材质，各对象保留自己的身份与变换。通过原实例表、可见性与绘制路径执行；示例不拥有第二套批处理、裁剪或空间树。

拖动旋转、滚轮/双指缩放，Home复位。相机距离分别18m/65m，原远裁剪100m。实际作者目录与尺寸见参数收据；原生产诊断显示提交对象、网格上传、绘制工作和资源。作者实例数及CPU提交数都不是GPU裁剪后的可见数。复制JavaScript可在独立Canvas宿主运行，无模型下载或XSL依赖。原生同源入口为`cargo run -p xor-render --features wgpu-backend --example minimal_scene -- fresh.ppm --board instances-1024`，输出必须尚不存在。

这两个案例用于共享资源与切换/重绘验证，不是ISM/HISM算法开关比较。HISM完整效率、大规模持续帧时、每实例custom data、植被风动/受光/LOD联动保持开放。

## 连续渲染与帧率（2026-12-10）

默认按浏览器rAF节奏持续渲染，性能栏提供FPS、平均/最大帧间隔、超过16.67/33.33ms的间隔数、宿主调用墙钟及统计原件。支持暂停/重置；后台暂停并在恢复时重置。初始HDR/IBL准备不计入稳定窗口，场景/参数/尺寸更改重新采样；相机交互提交也计入，避免漏算交互帧。当前窗口保留近期约2秒、最多512个间隔，实际样本数/窗口时长、物理分辨率和DPR随原件一起显示。

FPS来自已成功完成宿主render调用的实际间隔，包含浏览器调度与宿主开销，受显示刷新率约束；不是GPU完成计时或显示器实际呈现统计。GPU时间戳及不可用/待回读状态保持原生产诊断语义，不用CPU墙钟推算GPU帧时。长帧不作离群剔除；暂停、隐藏、切换输入不跨窗口混记。

设备能力栏同时显示实际适配器信息（浏览器可能隐藏具体型号）。请求high-performance只表达偏好，不能证明使用独显；比较性能须固定实际适配器、相机、物理像素和AA配置，并记录同机其它GPU负载。4×完整逐样本着色与4×覆盖采样的片元成本不同，不能将切换质量后的帧率当作同画质优化。自动验收按有效时间窗口等待，不以90个间隔的门槛漏掉低于45FPS的场景。

连续帧直接消费已提交场景，不每帧重新select/configure或重建作者资产；每次最多一个在途Promise。用户应用/导航等当前帧释放WASM借用后执行，诊断DOM最多约4Hz刷新。报错停测并保留原错误，不通过空转或重试吞掉正常输入错误。

低层宿主可以复用独立的performance.mjs:createFrameLoop：提供异步frame回调（实际提交成功返回true，忙时false）、report回调和onError；通过setRunning/reset/dispose管理会话。它只负责浏览器宿主遥测及生命周期，GPU、空间算法与数值Owner不迁到JS。若宿主还有交互提交，调用observeFrame记录该次调用墙钟，避免只数连续循环而漏掉其它实际帧。

对照规范：[MDN rAF](https://developer.mozilla.org/en-US/docs/Web/API/Window/requestAnimationFrame)、[页面可见性](https://developer.mozilla.org/en-US/docs/Web/API/Page_Visibility_API)、[WebGPU计时边界](https://webgpufundamentals.org/webgpu/lessons/webgpu-timing.html)。本地dev与公开Pages release须分别测量；短窗口不证明持续游戏场景性能达标。

## 独立灯光与HDR后处理

灯光、实例和后处理测试场的目录入口默认使用标准4×MSAA＋FXAA：几何覆盖采样为4×，表面按像素着色。之前将完整逐样本模式无差别用于这些入口，覆盖4样本时会将完整PBR/多灯着色执行4次，造成明显GPU开销。`?example=lighting-mixed&aa=sampled-fxaa`和目录中的`lighting-mixed-sampled`保留原高质量对照；显式`aa`优先于场景默认。ToyCar、模型上的环境/太阳实验及材质案例保留原默认，固定AA对照仍拒绝冲突参数。

两种模式都保留原光源、材质、阴影、后处理和实际像素尺寸，但细纹理/高光抗锯齿质量不同；模式切换不是同画质算法优化，也不代表完整性能达标。视口下方显示当前策略和成本，复制调用沿实际选择。库本身的默认配置未改，完整逐样本能力没有删除。

lighting-directional/point/spot分别隔离原三种直接光源，HDR环境关闭；point-shadow/spot-shadow独立切换原局部阴影，保持光能与几何；lighting-mixed用九盏彩色Point/Spot验证原GPU灯表/Forward+消费。灯位标记为不投影的小球，范围用m、聚光输入为半角度。局部强度目前是原相对能量标尺（1000对应1，Shader原上限16），不是校准的lm/cd；物理单位、IES/cookie及面光/线光GPU路径仍开放，不把旧CPU AreaLight结构当成已接GPU。

post-bloom/tonemap/exposure共用12/6倍HDR发光场景，提供Bloom真实Pass开关、阈值/软膝/强度、EV和ACES/Reinhard。PostProcessSettings是原Production配置Owner的可热更新子集，复用BloomConfig和数值域，typed错误区分非有限/越界；无效请求保留旧值。原FrameGraph复用键增加Bloom拓扑，关闭后实际不编码Bloom Pass，下一帧附件/预算/旧读者仍沿原计划；不重建Renderer或Device。光照关闭不等于发光标记不可见，Bloom/发光也不等于GI或面积光照。

相机/视口更新沿最近提交的灯光与后处理选项，不泄露未应用的面板编辑。离开后处理场景恢复原默认后处理参数，避免污染其它示例。复制JavaScript包含当前真实配置调用；原生/WASM复用同一灯光作者夹具。更多后处理、天空/体积及完整参考画质保持原规划开放。
