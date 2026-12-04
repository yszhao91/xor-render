# Compute 作者夹具

本目录是 Renderer GPU 测试使用的固定作者输入，随 crate 源码发行。2026-12-02 从原演示项目逐字节迁入，来源、大小及 SHA-256 记录在 [SOURCES.json](SOURCES.json)。相邻 `.gitattributes` 沿原文件的 `-text` 合同保留换行字节，避免跨平台检出改变 Cook 来源摘要。原演示文件保留，测试不再读取它们，也不自动跟随演示文件变化。

`fixture.rs::Project::new` 使用 `include_bytes!`，将原字节写入显式指定的真实验收项目，再经原 `ImportPipeline::cook_shader_module` 和公共 Compute Host 编译、执行。`reverse.xsl` 与 `reverse.wgsl` 保持原工作组、绑定、override 及计算语义；这里没有替代着色器或 CPU 模拟。

Fullscreen/Graphics 测试同样复用该项目初始化，随后用 crate 内已有 `two_pass.wgsl` 或 `mesh.{xsl,wgsl}` 覆写项目作者文件，原数值、预算、目标池和 DeviceLost 验收仍走原链。

运行者须把 `XOR_ACCEPTANCE_EXAMPLES_DIR` 指向当前仓库可写的 `examples` 目录，保存每次真实项目和结果；该目录不必位于 Xor 开发机的 D 盘。没有 GPU 的环境不能把 ignored GPU 用例当作已通过。

导出前须将这两个新源码文件及来源记录纳入 tracked/显式 include 清单；原导出器会核查 `include_bytes!` 的相对路径和所属仓库，不依赖公开包之外的 `mixed-workbench`。
