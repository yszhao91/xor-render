# xor-render 导出说明

固定 Git revision 的发布候选，仍需编译/运行验收。来源和 SHA 见 SOURCES.json。

源码唯一归属仍是 Xor 源仓库；不要在导出目录维护另一份算法。

Cargo 依赖包的根 patch 不会传递给最终消费者。最终应用必须在自己的根 Cargo.toml 添加以下补丁，并把占位符替换为与 xor-render 相同的已发布 commit：

```toml
[patch.crates-io]
naga = { git = "https://github.com/yszhao91/xor-render", rev = "<XOR_RENDER_COMMIT>" }
naga_oil = { git = "https://github.com/yszhao91/xor-render", rev = "<XOR_RENDER_COMMIT>" }
winit = { git = "https://github.com/yszhao91/xor-render", rev = "<XOR_RENDER_COMMIT>" }
```

UI 和 Renderer 必须引用同一个 xor-render revision；所有 RCMG 依赖同样使用一个固定 revision，避免公共类型分裂。

资产 Cook 缓存还需将 XOR_ASSET_DEPENDENCY_LOCK 显式绑定最终应用自己的实际 Cargo.lock，再用 --locked 构建。未配置时相关内置导入仍执行，但不持久复用；显式无效配置会构建失败。不要绑定 Xor 源仓库锁或依赖包附送的锁。接口与范围见 xor-asset/docs/COOK_DEPENDENCY_IDENTITY.md；Renderer 仓库 examples/oss-asset-cook 验证实际 PNG 两次导入的冷缓存命中。
