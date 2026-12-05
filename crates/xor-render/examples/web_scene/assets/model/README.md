# ToyCar真实模型来源与离线准备

原件来自Khronos glTF Sample Assets固定提交`e124e8d8d7330a5372bc2b4d00d39a4a9d7997ea`，完整声明见[上游原README](UPSTREAM-README.md)；Guido Odendahl制作原车模型，Eric Chadwick制作扩展与场景。许可为[CC0](../LICENSE-CC0.txt)。[原GLB](ToyCar.glb)保持原字节，SHA-256：`01a60862de55cd4b9f3acfab0b0def86451800f9c42467fcd61052c16cb9838c`。

原`ModelImporter::import_with_source_proof`同次捕获、导入、语义mip与原模型payload编码；`prepare_model`再用同Owner解码/重编码，并验证原模型到生产资产映射。切线采用CompleteGeneratedDegenerate，实际补全计数在[收据](manifest.json)，不伪装成作者切线。没有创建Cook缓存记录或另一种模型/材质格式。

原载荷41,403,158字节，SHA-256：`f4f7136e0ab2929d203c3b1785a2c13fe8181d2feef692a1f5d4fa5201127dd9`；gzip传输7,473,700字节。解压只恢复原字节，WASM仍用`decode_model_payload`和`model_bundle`，不在JS解析几何/材质。长度上限来自原WASM宿主；校验失败不能显示基础体冒充模型。纹理/顶点Arc和GPU驻留复用，修改相机不重导入。

从Xor或独立Renderer仓库根准备新载荷（所有输出必须尚不存在，先按各仓库构建纪律检查空间）：

```sh
cargo run -p xor-render --features wgpu-backend --example prepare_model -- path/to/ToyCar.glb fresh-model.payload > fresh-receipt.json
python crates/xor-render/examples/web_scene/prepare_model_assets.py --source path/to/ToyCar.glb --payload fresh-model.payload --receipt fresh-receipt.json --upstream-readme path/to/UPSTREAM-README.md --revision e124e8d8d7330a5372bc2b4d00d39a4a9d7997ea --output fresh-model-assets
```

网页中的最大展示范围为2m，原GLB顶点和实际米制单位不改写；整体变换及真实源范围在收据中。地面位于模型下2cm。默认固定模型不包含动画播放或任意文件编辑；材质族、参考画质、持续性能及设备恢复分别验收，不能只看模型可绘便宣称全引擎达标。
