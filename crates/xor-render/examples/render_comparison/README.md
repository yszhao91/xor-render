# 同源场景与真实窗口比较入口

`render_comparison`复用现有公开示例的网格、灯、实例及材质装配。`export`导出中性输入，`window`运行实际wgpu Surface；没有第二套渲染器或几何算法。输出目录必须不存在。

```powershell
$env:CARGO_INCREMENTAL = '0'
cargo run --release -p xor-render --features wgpu-backend --example render_comparison -- export lighting-mixed ./comparison-fixture
cargo run --release -p xor-render --features wgpu-backend --example render_comparison -- window lighting-mixed ./comparison-window --width 1280 --height 720 --seconds 12 --warmup 5 --present immediate
```

场景：`lighting-directional`、`lighting-mixed`、`instances-64`、`instances-1024`、`material-matrix`、`material-normal`、`lighting-spot-shadow`。法线场景另需`--payload <prepare_model导出的原始模型payload>`，不能省略后用不同纹理替代。

测量时间1–60秒、预热1–60秒；为限制原始附件规模，单次最多保留100,000帧，超出即明确拒收，不截断成绩。它是本例程的附件预算，不是渲染器网格或场景容量门槛。

所有长度使用m。默认1280×720，普通4×MSAA、固定相机、无环境IBL/Bloom/FXAA。阴影场景使用512局部阴影图。实例相机覆盖完整生成域。只支持已验证的Windows DX12窗口路径；未测平台不填性能成绩。窗口模式要求Release，`--present fifo`与`immediate`不可混表。

`report.json`保留逐帧主机间隔、编码时间、实际适配器与附件尺寸、异步GPU查询及最后诊断。主机间隔不是显示器FPS；异步GPU尾部尚未消费的样本也不是完整呈现时间。跨引擎对照应使用同一采集器观测两端应用Present，另列可用的显示数据，不能将离屏吞吐量混入窗口成绩。

比较前核对实际GPU、物理像素、前台状态、相机、完整可见覆盖、纹理/mip、材质/灯输入与实际抗锯齿。保留BRDF、ACES、阴影过滤和导入退化面差异；同输入成本对照不自动等于像素相同的画质排名。预热后串行ABBA，保存各轮P50/P95/P99和异常轮次，不只报最快均值。

```powershell
cargo test -p xor-render --features wgpu-backend --example render_comparison
```
