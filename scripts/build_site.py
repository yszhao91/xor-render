"""构建独立 GitHub Pages 站点；缺真实产物即失败，不将占位页发布成演示。"""
import argparse
import hashlib
import json
import os
import posixpath
import re
import shutil
from pathlib import Path
from urllib.parse import quote

from site_templates import index_page, stylesheet

MAX_BYTES = 512 * 1024 * 1024
STATIC_SUFFIXES = {".html", ".js", ".mjs", ".css", ".json", ".wasm", ".md", ".png", ".svg", ".woff", ".woff2", ".ttf", ".otf", ".txt", ".rs", ".hdr", ".xsl", ".ts", ".gz", ".glb"}


def relative_file(root, value):
    relative = Path(value)
    if relative.is_absolute() or ".." in relative.parts:
        raise ValueError(f"路径必须在独立仓库内：{value}")
    path = root / relative
    cursor = path
    while cursor != root:
        if cursor.is_symlink():
            raise ValueError(f"不允许跟随链接：{value}")
        cursor = cursor.parent
    if not path.resolve().is_relative_to(root):
        raise ValueError(f"路径越界：{value}")
    return path


def readme_for_site(text, source, repository, revision):
    """网站只复制演示和 API；README 的源码相对链接指向同一版本仓库。"""
    def link(match):
        target = match.group(2)
        if target.startswith(("#", "/")) or ":" in target:
            return match.group(0)
        path = posixpath.normpath(posixpath.join(posixpath.dirname(source), target))
        return match.group(1) + repository + "/blob/" + revision + "/" + quote(path, safe="/#") + ")"
    return re.sub(r"(\]\()([^\s)]+)\)", link, text)


def build(root, output):
    root = root.resolve()
    config = json.loads((root / "site.json").read_text(encoding="utf-8"))
    output = relative_file(root, output)
    # 新目录才可创建，不能覆盖源码、上次证据或半成品后继续冒充通过。
    if output == root or output.exists():
        raise ValueError("网站输出必须是仓库内尚不存在的新目录")
    demo = relative_file(root, config["demo"]["directory"])
    binding = config["demo"]["binding"]
    docs = root / "target/doc"
    required = [demo / "index.html", demo / f"pkg/{binding}.js", demo / f"pkg/{binding}_bg.wasm",
                docs / config["api_crate"] / "index.html", relative_file(root, config["readme"])]
    for source in required:
        relative_file(root, source.relative_to(root))
        if not source.is_file():
            raise ValueError(f"缺少实际构建产物：{source.relative_to(root)}")
    if (demo / f"pkg/{binding}_bg.wasm").read_bytes()[:4] != b"\0asm":
        raise ValueError("演示产物不是有效 WASM 文件")
    copies = []
    for folder, destination in ((demo, Path("demos")), (docs, Path("api"))):
        for source in sorted(folder.rglob("*")):
            relative_file(root, source.relative_to(root))
            if source.is_file() and source.suffix in STATIC_SUFFIXES and not any(p.startswith(".") for p in source.relative_to(folder).parts):
                copies.append((source, destination / source.relative_to(folder)))
    licenses = config.get("licenses")
    if (not isinstance(licenses, list) or not licenses
            or any(not isinstance(path, str) or not path for path in licenses)
            or len(set(licenses)) != len(licenses)):
        raise ValueError("网站必须包含逐文件、无重复的许可来源清单")
    for relative in licenses:
        source = relative_file(root, relative)
        if not source.is_file():
            raise ValueError(f"缺少已声明许可文件：{relative}")
        copies.append((source, Path("licenses") / Path(relative)))
    for document in config.get("documents", []):
        source = relative_file(root, document["source"])
        destination = Path(document["destination"])
        # 文档只发布到固定文档区，不能覆盖脚本、首页、API或演示产物。
        if destination.is_absolute() or ".." in destination.parts or destination.parts[:1] != ("docs",):
            raise ValueError("网站文档目标必须在docs目录")
        if not source.is_file():
            raise ValueError(f"缺少网站文档：{document['source']}")
        copies.append((source, destination))
    total = sum(source.stat().st_size for source, _ in copies)
    if total > MAX_BYTES:
        raise ValueError(f"网站超过明确预算：{total} > {MAX_BYTES} bytes")
    commit = os.environ.get("GITHUB_SHA", "")
    if commit and (len(commit) != 40 or any(c not in "0123456789abcdef" for c in commit)):
        raise ValueError("GITHUB_SHA 必须是完整提交号")
    output.mkdir(parents=True)
    ledger = []
    for source, destination in copies:
        target = output / destination
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
        if config["owner"] == "rcmg" and destination == Path("demos/catalog.html"):
            content = target.read_text(encoding="utf-8")
            for prefix in ("../../rcmg/", "../../"):
                content = content.replace(f'content="{prefix}docs/examples/catalog.json"',
                                          'content="../docs/examples/catalog.json"')
            target.write_text(content, encoding="utf-8")
        ledger.append({"path": destination.as_posix(), "bytes": target.stat().st_size,
                       "sha256": hashlib.sha256(target.read_bytes()).hexdigest()})
    (output / "index.html").write_text(index_page(config, commit), encoding="utf-8")
    readme = readme_for_site(required[-1].read_text(encoding="utf-8-sig"), config["readme"], config["repository"], commit or "HEAD")
    (output / "README.md").write_text(readme, encoding="utf-8")
    (output / "site.css").write_text(stylesheet(), encoding="utf-8")
    (output / ".nojekyll").write_text("", encoding="utf-8")
    (output / "build.json").write_text(json.dumps({"repository": config["owner"], "commit": commit or None,
        "runtime_status": "not_verified_by_static_build", "copied_bytes": total, "artifacts": ledger}, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    return {"output": str(output), "files": len(ledger), "bytes": total, "runtime_status": "not_verified_by_static_build"}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", default="_site")
    args = parser.parse_args()
    print(json.dumps(build(Path(__file__).resolve().parent.parent, args.output), ensure_ascii=False))
