# 同条件渲染对比

[实时比较](./index.html) · [实测报告与28张截图](./report.html) · [结构化结果](./report-data/report.json)

仅覆盖7组共同静态场景：方向光、九灯、64/1024实例、材质矩阵、法线材质、聚光阴影。旧示例目录不在本次性能测试范围。

Web使用真实xor-render WebGPU与固定three.js r187 WebGPU；不以WebGL代替。两者串行使用同一Canvas，共用原始几何、材质参数、纹理mip、相机和普通4×MSAA。拖动旋转，滚轮缩放，Home复位；曝光仅用于观看。公平测试恢复原机位、0 EV，按Xor/three.js/three.js/Xor预热和采样，保留全部轮次。切换时等待已提交GPU工作并释放原设备资源。

本地页显示提交完成间隔及其长尾，不是显示器FPS；GPU时间戳不可用时显示未测，不填0。切到后台或取消的测试不能发布为合格成绩。正式测试还须在外部核对操作系统窗口是否前台、最小化及遮挡，并关闭其他GPU负载。浏览器刷新率可能限制提交速率。

App结果来自Xor原生Surface程序与UE 5.9 Development独立程序，同一RTX3070 Laptop、DX12、1280×720、不锁帧。UE在导入边界将m转为cm一次。PresentMon 2.6.1共同采集应用Present，不能冒充显示或GPU完成FPS；UE不是编辑器进程，Xor也不是完整编辑器负载。

BRDF、ACES、光衰减及阴影过滤并非像素等价。UE官方glTF导入移除球体退化三角形，不能声称所有GPU索引完全相同。Web基线缺少操作系统前台监控，异常慢轮次保留且原因未定位；结果的适用范围见报告。

几何来自`render_comparison`原生示例导出的中立fixture；相机运算复用Rust原SceneConfig，不另写JS轨道数学。原模型与纹理解码沿用原示例Owner。three.js源码、MIT许可证、版本与SHA256位于`vendor/three`。法线纹理gzip仅为无损传输，解码长度按原RGBA8尺寸校验。

原生入口：`cargo run --release -p xor-render --features wgpu-backend --example render_comparison -- window lighting-mixed ./comparison-window --width 1280 --height 720 --seconds 12 --warmup 5 --present immediate`。输出须为新目录。私有产品仓库中的`examples/renderer-comparison`保存UE项目自有导入脚本、窗口/PresentMon采集及报告生成器；不公开UE安装文件、打包二进制、私有项目或原始进程日志。

报告引用：[UE Forward/MSAA](https://dev.epicgames.com/documentation/unreal-engine/forward-shading-renderer-in-unreal-engine?lang=en-US)、[UE性能分析](https://dev.epicgames.com/documentation/unreal-engine/introduction-to-performance-profiling-and-configuration-in-unreal-engine)、[three.js WebGPURenderer](https://threejs.org/manual/pages/webgpurenderer)、[PresentMon采集兼容问题](https://github.com/GameTechDev/PresentMon/issues/748)。
