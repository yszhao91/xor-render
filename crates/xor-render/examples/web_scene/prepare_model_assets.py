"""打包原Owner已验证的ToyCar载荷；只做传输压缩、来源核对和资源分发。"""
import argparse
import gzip
import hashlib
import json
import re
import shutil
from pathlib import Path


def digest(data):
    return hashlib.sha256(data).hexdigest()


def prepare(source, payload, receipt, upstream_readme, revision, output):
    if not re.fullmatch(r"[0-9a-f]{40}", revision):
        raise ValueError("必须指定已核验的完整官方源提交")
    if output.exists():
        raise ValueError("输出必须为新目录；保留此前来源与验收，不覆盖已发布载荷")
    report = json.loads(receipt.read_text(encoding="utf-8-sig"))
    if report.get("schema") != "xor-model-preview-payload/1" or report.get("status") != "prepared":
        raise ValueError("缺少原prepare_model成功收据")
    data = payload.read_bytes()
    if len(data) != report["payload_bytes"] or digest(data) != report["payload_sha256"]:
        raise ValueError("原payload与Owner收据不一致")
    original = source.read_bytes()
    proof = report["source_proof"]
    if proof["external"] or source.name != "ToyCar.glb":
        raise ValueError("本打包入口只发布自包含ToyCar.glb；不能漏掉其它来源文件")
    if len(original) != proof["main"]["bytes"] or digest(original) != bytes(proof["main"]["sha256"]).hex():
        raise ValueError("原GLB在导入后改变，拒绝伪造同次来源")
    compressed = gzip.compress(data, compresslevel=6, mtime=0)
    if gzip.decompress(compressed) != data:
        raise ValueError("标准gzip传输往返失败")
    report["transport"] = {"codec": "gzip", "bytes": len(compressed), "sha256": digest(compressed)}
    report["source"] = {"name": "ToyCar", "license": "CC0-1.0", "sha256": digest(original),
                        "revision": revision, "url": f"https://raw.githubusercontent.com/KhronosGroup/glTF-Sample-Assets/{revision}/Models/ToyCar/glTF-Binary/ToyCar.glb"}
    output.mkdir(parents=True)
    (output / "ToyCar.payload.gz").write_bytes(compressed)
    (output / "manifest.json").write_text(json.dumps(report, ensure_ascii=False, sort_keys=True, indent=2) + "\n", encoding="utf-8")
    shutil.copyfile(source, output / "ToyCar.glb")
    shutil.copyfile(upstream_readme, output / "UPSTREAM-README.md")
    (output / "README.md").write_text(f"""# ToyCar真实模型来源与离线准备

原件来自Khronos glTF Sample Assets固定提交`{revision}`，完整声明见[上游原README](UPSTREAM-README.md)；Guido Odendahl制作原车模型，Eric Chadwick制作扩展与场景。许可为[CC0](../LICENSE-CC0.txt)。[原GLB](ToyCar.glb)保持原字节，SHA-256：`{digest(original)}`。

原`ModelImporter::import_with_source_proof`同次捕获、导入、语义mip与原模型payload编码；`prepare_model`再用同Owner解码/重编码，并验证原模型到生产资产映射。切线采用CompleteGeneratedDegenerate，实际补全计数在[收据](manifest.json)，不伪装成作者切线。没有创建Cook缓存记录或另一种模型/材质格式。

原载荷{len(data):,}字节，SHA-256：`{digest(data)}`；gzip传输{len(compressed):,}字节。解压只恢复原字节，WASM仍用`decode_model_payload`和`model_bundle`，不在JS解析几何/材质。长度上限来自原WASM宿主；校验失败不能显示基础体冒充模型。纹理/顶点Arc和GPU驻留复用，修改相机不重导入。

从Xor或独立Renderer仓库根准备新载荷（所有输出必须尚不存在，先按各仓库构建纪律检查空间）：

```sh
cargo run -p xor-render --features wgpu-backend --example prepare_model -- path/to/ToyCar.glb fresh-model.payload > fresh-receipt.json
python crates/xor-render/examples/web_scene/prepare_model_assets.py --source path/to/ToyCar.glb --payload fresh-model.payload --receipt fresh-receipt.json --upstream-readme path/to/UPSTREAM-README.md --revision {revision} --output fresh-model-assets
```

网页中的最大展示范围为2m，原GLB顶点和实际米制单位不改写；整体变换及真实源范围在收据中。地面位于模型下2cm。默认固定模型不包含动画播放或任意文件编辑；材质族、参考画质、持续性能及设备恢复分别验收，不能只看模型可绘便宣称全引擎达标。
""", encoding="utf-8")
    return {"payload_bytes": len(data), "transport_bytes": len(compressed), "source_sha256": digest(original)}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("source", "payload", "receipt", "upstream-readme", "output"):
        parser.add_argument("--" + name, type=Path, required=True)
    parser.add_argument("--revision", required=True)
    args = parser.parse_args()
    print(json.dumps(prepare(args.source, args.payload, args.receipt, args.upstream_readme, args.revision, args.output)))
