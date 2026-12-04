# 真实外部 PBR 模型画质观察

2026-10-03，基线 `8af038ac`。这是公共生产 API 的开发验证宿主，不新增作者操作、渲染算法或第二套渲染器；不提升专业能力矩阵的完成状态。

## 编码前的职责与合同

- `pbr_showcase.rs` 只装配模块、处理结果。`arguments.rs` 处理有界命令行输入。
- `assets.rs` 默认使用原静态配方，显式 `--dynamic` 使用原骨骼/形变配方；作者节点、切线、语义 mip 和材质均沿现有 `mesh_from_model/material_from_model` 进入生产资产。
- `environment.rs` 使用真实 `EnvironmentImporter` 和 `RenderEnvironmentAsset`；保留 HDR 辐射值，仅显式记录环境旋转、强度和曝光。
- `scene.rs` 负责展示相机、单个中性地面与明确的方向灯。模型仅整体等比缩放/居中，贴图保持完整作者分辨率。
- `runner.rs/capture.rs` 使用实际 `GpuContext/WgpuCanvasRenderer` 公共生产入口、HDR ready 验证、真实提交/完成与最终 sRGB 附件回读。没有独立材质 Shader，没有截图替身。
- 所有新增普通叶不超过300行、聚合不超过150行。Root 统一构建和实际 GPU 运行；两个代理分别负责资产和回读/执行，文件不交叉。

使用官方固定提交的 DamagedHelmet 原件与 Poly Haven Studio Small 09 2K HDR。原件、完整许可、逐文件SHA和下载清单位于 D盘 `.tmp/pbr-showcase/`，不把临时模型和构建文件提交主线。DamagedHelmet 当前许可记录包括 ctxwing（2018，CC BY4.0）及原作者 theblueturtle_（2016，CC BY-NC4.0）；本次用于内部渲染观察。环境许可为CC0。

输出原始紧凑 RGBA8、实际配置/设备/资产/帧诊断 JSON。PNG仅对原始RGBA编码，不调整颜色、锐化或修图。观察至少三个相机角度、完整模型和局部细节；明显异常先定位资产/相机/管线。单模型截图只能证明这次视觉表现，不能证明建筑GI、物理玻璃、TAA、大场景性能或整体专业验收。

可复制的运行入口（先下载上述原件到给定目录）：

```powershell
cargo run -p xor-render --example pbr_showcase --features wgpu-backend --release --locked -- --model .tmp/pbr-showcase/assets/DamagedHelmet/DamagedHelmet.gltf --environment .tmp/pbr-showcase/assets/studio_small_09_2k.hdr --output .tmp/pbr-showcase/output-fresh --backend vulkan --distance 4.4
```

E66 增加显式世界位置展示入口，默认仍采用原局部场景和相机路径。追加
`--world-origin "100000,-100000,50000" --world-error 0.001` 可将同一模型、地面、灯和
展示相机装配为 f64 世界位置源，经公共 `set_world_scene` 与
`render_world_frame` 完成相减、局部化和真实生产出图。
误差预算须为有限正值；仅设置 `--world-error` 而没有世界原点会拒绝。
全部世界源/相机先于设备创建预检，报告记录实际世界原点、预算及作者相机。
局部顶点、材质、HDR、照明和出图设置保持原合同；这是原 f32 局部模型的 f64 世界放置，
不恢复 glTF 导入前已经丢失的坐标精度，也不证明自动流送、逐 view 相对坐标、
Reverse-Z 或大规模建筑性能。

世界模式在全部候选图与诊断保存后，自动从同一份权威 f64 源经 `frame.localize`
生成近原点参考，再通过原公共 `set_scene` / `render_frame` 实际出图。
参考文件带 `-local-reference` 后缀，`report.world_same_source_reference` 逐视图记录
原始 RGBA 的逐字节严格比较、SHA、不同像素数和最大分量差，不使用像素容差。
额外重建、提交、回读全部用于验证，参考帧诊断单独保存，不并入原候选诊断或性能。
默认局部模式不生成参考。严格不等时保留候选、参考与完整报告，状态为
`failed_same_source_reference`，程序非零退出。

这个严格对照使用同一 f64 源局部化后的数据。将原 f32 局部位移加到大世界原点时，
f64 世界位置本身也可能舍入，不能据此宣称与原 f32 默认图逐字节相等。
`report.world_coordinates.source_roundtrip` 记录所有源位置往返的 `bit_exact`、
`max_abs_delta` 及具体位置、轴、源位值和局部化位值；保留量化差异，不吸附模型位移。

副作用是创建出图目录、原RGBA/PNG/JSON，不覆盖已有图片。缺资产、未知选项、超范围尺寸/相机、导入/设备/预算失败或8帧后HDR未就绪都会非零退出并给机器可读错误；成功输出完整报告。首次3.8距离的前视触及鼻部下沿，保留原图，仅以公开相机距离4.4另出完整构图，材质/照明/曝光未改。

2026-10-03 R8实际正常Release在RTX3070Laptop/Vulkan出3角1920×1080、4x场景MSAA；14556顶点/15452三角形、五张2048²/各12级mip完整。24个未定义UV角均为公开计数的几何补全、1角为独立数值恢复。已观察金属反射、作者磨损、法线细节及发光；单帧未见缺面/丢槽。GPU材质纯净和AO合同、严格检查通过；本次没有FPS或完整专业画质验收。

上述 E62 初版观察使用固定天空渐变，HDR 当时只用于照明与反射，这是历史出图边界。
当前 E63 已接通原 HDR Cube 的逐视图真实背景，E64 已接通 UV0/UV1、逐槽
`KHR_texture_transform` 和空间法线方差抗锯齿；不能继续把这些能力列为未实现。
UV2+、完整材质图、产品所需玻璃/专用表面及完整专业验收继续开放，状态以
[统一规划](../../../../process/designs/PROFESSIONAL_RENDERER_SYSTEM_PLAN.md)及
[E64 复核](../../../../process/reviews/RENDERER_E64_UV_DISTANCE_PBR_2026-10-03.md)为准。

原件R1导入发现10个精确退化UV面、24个实际Mikk未定义面角。R3又发现1个非零UV面的生成零切线：f32角权重归零，原版C参考也复现，同属性没有其他有效候选。示例显式选择生产Importer的`CompleteGeneratedDegenerate`策略：正常Mikk输出不变；UV缺角只继承唯一同属性健康候选，其余使用可记录的几何正交基；仅独立单贡献的数值零切线按原UV的f64面导数恢复，并独立计数。保留原三角形和法线贴图，不把UV几何补全叫恢复作者切线。默认Strict继续用于要求作者修复的流程；旧`CompleteUvDegenerate`只补精确零UV，不扩大范围。Cook选项和每基元载荷报告保存策略与计数，照片报告原样呈现。

E69 增加 `--taa` 无值开关，默认关闭。开启后沿同一真实生产 renderer/config，
每相机同 cut_revision 连续提交8帧，第8帧在同工厂 encoder 回读最终 sRGB 图片；
默认仍每相机1帧。HDR准备仍最多8次真实提交并等待 Ready。所有帧通过
`GpuContext::create_frame_encoder` / `render_frame` 或 `render_world_frame` /
`submit_frame`，每张图记录实际提交回执序号与 frame_index。回执不冒充呈现或FPS。

显式世界模式的近原点参考使用同份f64源，每相机相同cut及8帧，候选总帧数为8*N，
确保两条实际路径起始Halton相位mod8一致。保留逐字节RGBA和非零退出合同，
不添加图像容差。TAA实际资源/PSO/Device不足时原生产准入失败，不提高预算、
关闭作者MSAA或发布静默替代图。

E70增加显式`--specular-aa`，在原生产主图Direct/IBL与Surface使用同几何高光过滤参数；缺省Disabled，CAD停用。可与`--taa`及世界源组合。该入口不会烘改贴图、normal.scale、曝光或色调映射；它不代表法线纹理统计过滤、全部TAA或专业引擎品质验收。

E72 增加无值开关 `--normal-statistics`：使用公开模型导入器的显式
`MomentsV1` 配方，原作者法线图片和所有 mip 保持不变，生成原源单位方向的
一阶/二阶矩两张 RGBA16F 侧载，并启用 `GeometricAndTexture`。
它可与 `--taa`、`--specular-aa` 和世界源组合；默认不生成、不加载统计侧载。
报告记录实际统计链数、逻辑字节与模式，缺侧载的材质只执行原几何过滤。
统计链进入原资源预算和帧图，作者与统计尾必须同版，设备能力或预算不足时明确失败。

每个统计 texel 合计16B；2048²完整链新增89,478,480B逻辑纹理容量，
并增加两个实际采样绑定。这不是物理显存或性能测量。
当前统计描述原始单位 texel 分布，不能等同作者 RGB 双线性采样后归一化的分布；
GGX 带宽也是小散布近似。固定8倍高采样参考中，HDR MAE 从8.158513增加到9.552428
（约17.09%），因此这项能力目前只完成数值、配对与寿命验证，画质改进仍待解决，
不得用出图或合同通过宣称画质达标。该8倍参考在极窄高光上有周期相位混叠，
未证明连续积分收敛；17.09%仅是有限参考误差变化，不能说是真实画质变化。
CAD、Disabled和旧无侧载包保持原路径。


E73增加无值开关 `--normal-footprint`，启用公开 `TextureFootprint` 模式。
它直接借作者法线纹理、原sampler、变换后UV及实际驻留尾，每像素有界4×4子足迹，
子梯度为原梯度/4；不强制LOD0，不烘改作者图片，不需要统计侧载。
实际level0两轴完整足迹各超过4 texel或框架退化时只保留几何过滤。
旧12项绑定与原预算保持，新增逻辑纹理容量为0，最多增加16次normal采样；
采样计算成本与整体画质仍需要测量，不能用无侧载容量推断免费或提速。

可与 `--taa`、`--specular-aa` 和世界源组合，和 `--normal-statistics` 同时指定会明确拒绝。
默认仍Disabled。报告分别记录实际模式、子足迹上限与统计链为0，
新运行包选择性使用V10，旧模式和V1–9字节语义不改变。
它是有限像素内积分与有界GGX宽化近似，不能恢复已裁掉的更细mip，
不宣称精确BRDF卷积、无限缩小或完整专业品质；E72原源m/Q模式继续保持原含义。

E73实际正常Release已出1920×1080专业模型：默认RGBA严格保持E72，
`--normal-footprint --taa`沿真实生产管线提交八帧且统计链数/容量为0。
九不同CPU、两真实Vulkan综合及最终全目标严格检查通过；有限方向/roughness
数值、旧资源寿命与品质/FPS结论分别记录在
[E73验收](../../../../process/reviews/RENDERER_E73_NORMAL_FOOTPRINT_2026-10-04.md)。
专业整体画质、真实GPU成本与建筑规模仍未验收。
## 动态模型

皮肤或形变模型使用 `--dynamic` 沿同一公开生产导入配方保留作者数据，默认出图采用原 bind/rest 姿态；单帧图不代表动画播放验收。
