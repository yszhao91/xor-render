# 任务执行器的平台合同

`JobExecutor` 是注入接口，`JobSystem` 是现有原生工作池；两者不是同一个平台能力声明。

| 入口/能力 | 原生 | 浏览器 wasm32-unknown-unknown |
| --- | --- | --- |
| `Job`、`JobExecutor`、取消/句柄类型 | 保留 | 保留同一 CPU 任务合同 |
| `JobSystem::native_threads_supported()` | true | false |
| `JobSystem::new(workers)` | 原有线程工作池 | 无同步构造入口 |
| `JobSystem::try_new(workers)` | 调用原构造；线程生命周期不变 | 返回 `UnsupportedPlatform`，不启动任务 |
| 后台状态/队列与完成回执 | 原工作池真实执行、析构后才终结 | 尚无内置 Web Worker 执行器 |
| Renderer 环境准备 | 注入原 `Arc<dyn JobExecutor>` | 不得注入主线程同步伪后端冒充非阻塞准备 |

本片不新增调度器，不修改任务身份、取消、归还原任务和容量合同。
跨平台调用方先 `try_new` 或检查能力；Web 不应尝试 `std::thread::spawn`。
原生构造中的 OS 线程创建失败仍沿现有 `std::thread::spawn` 行为，不能把新增平台准入称为全面线程错误修复。

后续真实浏览器后台执行需要 Web Worker、任务数据传输/共享内存合同、生命周期、
取消和预算，以及原 `DetachedJobHandle` 状态所有者接线。仅 `spawn_local`/Promise
不会使 CPU 闭包成为后台任务。本片不提供这种替代，也不承诺 Web 环境预过滤已经可用。

`tests/platform_contract.rs` 分别核对原生真实执行与浏览器明确拒绝；原线程池回归仍只在原生运行。
