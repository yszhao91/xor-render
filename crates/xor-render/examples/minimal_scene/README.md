# 程序生成场景：原生 GPU 回读

[入口](../minimal_scene.rs)、[共享宿主](host.rs)与[场景数据](scene.rs)使用真实 `GpuContext` / `WgpuCanvasRenderer` / 共同帧，生成金属立方体、粗糙球体、地面和方向灯，再读回 PPM。Web 示例复用相同场景和宿主正文。

默认不下载模型，不引用G1/UDS私有资源；基础体由源码生成。可选`--studio`加载随例HDR与Python XSL，`--model <payload>`加载原Owner准备的静态模型及作者材质，二者均复用Web宿主与生产Renderer。场景局部长度单位为米，相机近平面0.05 m、远平面100 m。

## 运行

需要 Rust 1.94+ 和可用原生 GPU。以下从独立 xor-render 仓库根或 Xor 根运行：

```powershell
cargo run -p xor-render --example minimal_scene --features wgpu-backend -- xor-scene.ppm
```

可选`cargo run -p xor-render --example minimal_scene --features wgpu-backend -- fresh-model.ppm --model fresh-model.payload`；载荷来自[同源准备入口与CC0模型](../web_scene/assets/model/README.md)。输出分别打印模型收据与生产诊断，等待当前材质需要的HDR/Sheen派生就绪才回读图像。输入与就绪失败明确返回，不输出未完成画面冒充结果。

若希望独立测量 release，可显式选择 `--release`，但要单独记录构建配置和空间成本，不将 debug/release 时间混比。示例拒绝覆盖已存在的输出文件，换一个输出名称再次运行。

PPM 是图像而非运行报告；用支持该格式的查看器打开。源码执行失败会返回错误，不以空图或清屏算成功。Xor 开发树内必须先通过实际 target 的原空间准入并保持 `CARGO_INCREMENTAL=0`。

## 接线内容

`host.rs` 的 `Demo` 是示例私有助手，不是 Renderer 公共 API。它展示的库调用顺序为：

1. 同一 Instance 请求 Adapter/Device/Queue，使用实际设备限额。
2. `try_with_context_async` 完成资源/PSO 校验，再保存 Renderer。
3. `replace_scene` 安装程序场景。
4. 以原 `create_frame_encoder` 创建共同帧，`render_frame_async` 编码。
5. `submit_frame` 后执行原生读回；失败或取消丢弃整个候选帧。

示例只覆盖有限基础 PBR 场景，不证明 HDR、全部作者材质、Compute/Post、资产 IO、移动端、全平台颜色等价或持续帧率。真实 GPU 结果、画质和性能分项记录。

## 已取得的原生证据

2026-12-02 已实际运行上述入口，通过原 Renderer 与 GPU 回读输出 `renderer-native.ppm`；设备为 **NVIDIA GeForce RTX 3070 Laptop GPU / Vulkan，驱动 610.88**。原始日志、图像位于 Xor 的 `process/reviews/evidence/open-source-2026-12-02/` 下的 `render-native-demo.log`、`renderer-native.ppm`。同节点严格检查通过，见 `render-strict-final-r2.log`。

本例包含的 **4 项无 GPU 配置合同全部通过，0 失败/忽略**，验证 Web 参数准入、材质/相机/太阳数据、原生默认值与视图模式选择，原件为 `render-controls-native.log`：

```powershell
cargo test -p xor-render --features wgpu-backend --example minimal_scene controls_tests
```

Web 示例的 r4 另验证了 9 组真实交互及逐组重置；原生执行、CPU 配置测试和 Web 交互分别计证。当前尚未完成原生与 Web 同场景逐像素颜色/画质对照，也没有在此证明持续负载性能。

浏览器入口见 [web_scene](../web_scene/README.md)。计划 [Renderer Pages 首页](https://yszhao91.github.io/xor-render/)提供在线版本和能力目录，未部署核验前不视为已上线。
