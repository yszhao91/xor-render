# 原生九灯持续性能测试

此入口直接复用网页`lighting-mixed`的场景、相机、质量配置和生产共同帧API，不另写灯光或材质。尺寸904×509实际像素，长度用m；13物体、9灯、4×MSAA、原Bloom/ACES/FXAA。普通像素着色与完整逐样本着色按ABBA运行四轮。

在仓库根执行：

```powershell
$env:CARGO_INCREMENTAL = '0'
cargo run --release -p xor-render --example native_scene_benchmark --features wgpu-backend -- --backend dx12 --power low --output .tmp/native-nine-lights-dx12
```

`--backend`可选`dx12`或`vulkan`；`--power low|high`只是设备偏好，实际名称、驱动和后端以报告为准，软件设备会拒绝。此入口拒绝调试构建；Xor开发树须遵守工作区构建空间预审及target复用规则。

每轮默认预热120帧，随后同时满足至少600帧及8秒才结束，可用`--warmup`、`--frames`、`--seconds`调整。`--width`/`--height`改变附件尺寸，不是CSS尺寸。单轮最多180秒/30000采样帧，失败保留日志；已有最终报告不会覆盖。

输出`report.json`包含每个样本、均值/P50/P95/P99/最大值和超16.67/33.33ms数量：

- `encode_ms`：生产Renderer与最终blit的CPU编码墙钟。
- `submit_ms`与`wait_ms`：共同帧提交和显式等待。
- `completion_ms`：本帧开始到GPU完成回调处理的墙钟。
- `gpu_encoded_ms`：GPU时间戳覆盖Renderer编码范围与最终blit；不含队列外等待或OS呈现。
- `gpu_pass_ms`：生产计时Owner的逐Pass数据，与本帧身份配对；缺失查询会失败。
- `serial_completed_throughput_fps`：实测帧数除以完整测量时长，包括统计开销。

这是逐帧提交并等待的**离屏完成吞吐**，不是窗口/显示器FPS，也不是异步多帧在途的吞吐上限。它含验证、查询及映射开销，不能与网页提交FPS直接相减后把差值全归因于语言。跨设备、后端、编译器、驱动或不同采样质量必须分开比较；需要同时审查GPU时间与长尾。

每轮结束才回读PNG，图片回读不计入测量。稳定采样要求PSO新增和顶点/索引上传为0、局部灯源数为9；GPU非预期错误立即停止。`partial.json`逐轮保留已完成数据，失败部分不能当成完整测试。
