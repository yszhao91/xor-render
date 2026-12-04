# xor-gpu

Xor UI与场景渲染共用的GPU设备来源、能力查询与帧提交。库不依赖App或编辑器，不创建第二套设备身份。

## Rust与Web

`GpuInstance`创建实例，`GpuContext::request_owned(...).await`请求真实设备和队列。
UI和Renderer共享同一个`Arc<GpuContext>`；帧参与者按原准备/提交/发布协议协作。
原生保留Send/Sync，浏览器依wgpu的WasmNotSend/Sync合同限制在页面执行线程。

`GpuErrorScope::begin(device)`包围一次同步GPU创建批，随后`finish().await`收集Validation/Internal/OOM。
只有成功才发布候选资源；不要在begin和finish之间穿插await或其它创建批。
浏览器不能使用pollster阻塞JavaScript线程；原生宿主可在同步入口等待同一异步实现。
错误和设备丢失仍由实际设备报告，编译WASM并不等于实际设备验收。

## Windows DXC部署

普通库引用不要求机器已有Xor工作区或DXC目录。需要随程序部署固定官方DXC时启用`bundled-dxc`，
先用包内`tools/prepare_dxc.py --download --archive <新的zip路径> --component-root <组件根>`准备，
再将`XOR_DXC_COMPONENT_ROOT`设为该组件根的绝对路径。已有官方zip可去掉`--download`。
Cargo只验证/复制已准备组件，不联网或扫描SDK。SHA、架构和许可证依据同包`tools/dxc-pin.json`。

默认关闭部署不会自动授权f16等功能；DX12请求SHADER_F16且选择Auto时仍要求已部署DXC，缺失明确失败。
其它显式编译器、Vulkan和WebGPU走原wgpu能力路径。Xor App/Runtime显式开启部署，保留既有能力。
