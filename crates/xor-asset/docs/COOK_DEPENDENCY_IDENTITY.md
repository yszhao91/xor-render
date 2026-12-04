# 独立消费时的 Cook 依赖身份

内置纹理、模型、材质、环境贴图、Lightmap、Shader Module 的 producer 指纹由实际算法源码、设置、适用时的编码器身份，以及构建宿主提供的实际依赖锁内容组成。`XOR-BUILTIN-COOK-PRODUCER/2` 不再直接包含 Xor 源仓库根文件。

构建前设 `XOR_ASSET_DEPENDENCY_LOCK` 为实际消费工程 Cargo.lock 的绝对路径。在消费工程的 `.cargo/config.toml` 也可配置：

```toml
[env]
XOR_ASSET_DEPENDENCY_LOCK = { value = "Cargo.lock", relative = true }
```

先生成锁，再使用 `--locked` 构建。构建脚本用标准 TOML 解析，要求受支持的 lock version、package 名称与版本字段、当前版本 xor-asset 条目；原始锁字节的 SHA256 编入生成代码。Cargo 监视配置环境与锁变化。锁路径只用于构建重运行追踪，不写入运行时身份或公开包。配置文件确实属于本次依赖解析由构建宿主保证；该检查不认证任意动态依赖、外部插件或全部依赖源码的完整供应链。

通过 `xor_asset::importers::cook_dependency_identity()` 查询：

- `Configured { lock_sha256 }`：已绑定锁内容，内置导入器按原有额外条件决定是否可缓存，例如 BC7 仍要求编码器身份。
- `NotConfigured`：未配置；这些导入器通过原 `cook_artifact_fingerprint` 的 `None` 合同禁止持久复用，真实读取、解码、Cook、发布仍执行。不能把它记录成完整缓存验收。
- 显式路径不可读、非绝对路径、非 UTF-8、非法 TOML 或不含当前 xor-asset：构建立即失败，不能静默退化成 NotConfigured。

同一个工作区会共享同一个 xor-asset 编译产物，故不能同时为它声明两份不一致的实际锁。独立消费示例在 `examples/oss-asset-cook`，配置与未配置的真实 PNG 冷管线回归在 `tests/cook_dependency_identity_contract.rs`；CI 分别构建执行两种模式。`XOR_TEST_EXPECT_DEPENDENCY_IDENTITY` 只检查期望模式，不改变生产行为。源码根的 Cargo 配置可能沿工作目录继承，未配置验收应在独立导出 checkout 执行并移除该环境变量。

仍开放：Heightfield / Terrain Control 的现有固定配方指纹尚未纳入这条完整 producer 身份链；本节点不将其算作缓存身份达标。浏览器没有本地持久文件缓存合同，本节点只验证原生文件导入与已有 Web 编译边界。
