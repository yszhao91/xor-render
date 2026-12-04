# 独立应用的真实 Cook 缓存示例

本例自己解析依赖并生成 `Cargo.lock`，通过公开 `ImportPipeline` 对程序生成的小 PNG 实际 Cook 两次，并重开管线。第二次须命中持久缓存；仅指纹相等不算通过。不引用 G1、UDS 或其它私人素材。

[实际消费者](src/main.rs)使用唯一资产导入 Owner；它不是渲染出图或浏览器文件系统示例。

## 运行

需要 Rust 1.94+。在 Xor 根或独立 xor-render 仓库根进入 `examples/oss-asset-cook`：

```powershell
cargo generate-lockfile
$env:XOR_ASSET_DEPENDENCY_LOCK = (Resolve-Path -LiteralPath Cargo.lock).Path
$env:CARGO_INCREMENTAL = '0'
cargo run --locked
```

Linux/macOS：

```sh
cargo generate-lockfile
XOR_ASSET_DEPENDENCY_LOCK="$PWD/Cargo.lock" CARGO_INCREMENTAL=0 cargo run --locked
```

Xor 开发树内还需先通过实际 target 的原空间准入，复用主线构建目录。独立 workspace 不自动复用父仓库 target；如果主线设置了 `CARGO_TARGET_DIR`，保留该统一设置。

## 锁与依赖身份

`XOR_ASSET_DEPENDENCY_LOCK` 指向**当前最终消费者实际解析的锁**，不是 Xor 根锁或依赖包附送的旧锁。未配置时真实导入仍可用，但依赖该身份的内置 Cook 不持久复用；显式无效配置导致构建失败。

本地 path 消费和固定 Git revision 消费分别验收。独立导出清单由发布工具改写，不手工复制第二份资产库；最终应用必须使用发行 `EXPORT.md` 中同一 xor-render revision 的根 patch。Git 分发不等于已发布 crates.io。

## 平台范围

这是原生磁盘/导入示例，不能直接当作浏览器 IndexedDB、Fetch 或任意本地文件访问。浏览器内存资产、文件选择与持久缓存需由宿主另行接线。示例无在线页面；计划 Pages 能力目录可介绍它，但不可将文档展示标作 WASM 实际执行通过。