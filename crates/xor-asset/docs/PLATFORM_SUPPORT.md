# 资源库平台边界

此表描述代码入口，不表示 WASM 构建、浏览器实测或所有导入器已经验收。
`xor-asset` 没有另建浏览器资产系统；既有格式、数值准入、来源身份和预算继续归原 Owner。

| 能力 | 原生 | 浏览器 wasm32-unknown-unknown |
| --- | --- | --- |
| `EnvironmentImporter::load_payload_bytes` | 原有 HDR 头解析、线性 RGBE 解码与峰值预算 | 同一公开字节入口，输入由宿主 Fetch/File 提供 |
| `TexturePayload::decode` 等已烘焙载荷 | 同一目录/摘要/长度验证 | 同一字节验证与解码，不需要文件系统 |
| `HeightfieldPayload::from_square_r16_le` | 同一 R16/尺寸/预算检查 | 同一入口；长度单位仍归调用方既有合同 |
| 资产身份、依赖图、内存缓存、材质载荷 | 原实现 | 保留；时钟使用 web-time，资源 UUID 随 xor-base 平台配置 |
| `ResourceLoader::load_async` 默认实现 | Tokio 后台本机文件读取 | 显式拒绝；宿主可覆盖为非 Send 的 JS/Fetch Future |
| `AsyncLoader` 闭包后台加载 | 原多线程运行时 | `new` 明确失败；不把闭包同步执行在页面线程 |
| `FileWatcher` / 本机目录热重载 | `hot-reload` 启用 notify | 同名构造明确失败；不返回假空监视器 |
| 按路径的源导入、磁盘缓存、Cook 发布 | 本机文件 API | 不是浏览器文件系统适配，不能把本机路径作为 URL |

浏览器宿主先使用权限允许的 Fetch、File、ArrayBuffer 获取字节，再调用已有字节入口。
本库不假设能读取任意本地路径，也不自动启动 Tokio、线程或第二套事件循环。
文件来源验证、外部 glTF 依赖和持久缓存需要宿主适配，不能因单文件字节解码可用就算完整导入系统已完成。
大型 HDR 解码、模型转换和预过滤仍是 CPU 重任务；页面线程调用会占用页面线程。
真实 Worker 执行器、取消/传输预算及浏览器性能验收仍待完成。

`tests/portable_bytes_contract.rs` 使用公开入口和解析预期验证线性辐射、高程端点、纹理字节、
截断及额度拒绝，不依赖临时目录、网络或另一个解码器。构建/运行结果由主线验收另行记录。
