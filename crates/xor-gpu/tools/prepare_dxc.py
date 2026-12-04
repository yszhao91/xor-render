#!/usr/bin/env python3
"""显式准备/部署固定官方DXC；Cargo只读复制此本地组件，不联网、不扫描SDK。"""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import struct
import tempfile
import urllib.request
import zipfile

HERE = Path(__file__).resolve().parent
PIN = json.loads((HERE / "dxc-pin.json").read_text(encoding="utf-8"))


def digest(path, algorithm="sha256"):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, algorithm).hexdigest()


def checked_files(root, files):
    for item in files:
        path = root / item["name"]
        if path.is_symlink() or not path.is_file():
            raise ValueError(f"组件文件不存在或为链接：{path}")
        if path.stat().st_size != item["bytes"] or digest(path) != item["sha256"]:
            raise ValueError(f"组件文件身份不符：{path}")


def machine(data):
    if len(data) < 64 or data[:2] != b"MZ":
        raise ValueError("DLL不是PE")
    offset = struct.unpack_from("<I", data, 0x3C)[0]
    if offset > len(data) - 26 or data[offset:offset + 4] != b"PE\0\0":
        raise ValueError("DLL的PE头无效")
    return struct.unpack_from("<H", data, offset + 4)[0]


def prepare(archive, destination, architecture):
    expected = PIN["archive"]
    if archive.stat().st_size != expected["bytes"] or digest(archive, "sha512") != expected["sha512"]:
        raise ValueError("官方DXC归档字节数/SHA512不符，保留原件且不发布组件")
    selected = PIN["architectures"][architecture]
    files = selected["files"]
    if destination.exists():
        checked_files(destination, files)
        manifest = json.loads((destination / "component.json").read_text(encoding="utf-8"))
        if (manifest["archive_sha512"] != expected["sha512"] or manifest["architecture"] != architecture
                or manifest["files"] != files or manifest["release"] != PIN["release"]
                or manifest["deployment"] != PIN["deployment"]):
            raise ValueError("已存在组件不是本次固定来源；不覆盖")
        return manifest
    destination.parent.mkdir(parents=True, exist_ok=True)
    temporary = Path(tempfile.mkdtemp(prefix=".dxc-stage-", dir=destination.parent))
    try:
        with zipfile.ZipFile(archive) as source:
            if len(source.infolist()) > 512:
                raise ValueError("DXC归档目录超过固定额度")
            for item in files:
                info = source.getinfo(item["archive_path"])
                if info.file_size != item["bytes"] or info.file_size > 32 * 1024 * 1024:
                    raise ValueError("DXC内层文件大小与固定清单不同")
                data = source.read(info)
                if hashlib.sha256(data).hexdigest() != item["sha256"]:
                    raise ValueError("DXC内层文件SHA256不同")
                if item["name"].endswith(".dll") and machine(data) != selected["pe_machine"]:
                    raise ValueError("DXC内层DLL架构错误")
                (temporary / item["name"]).write_bytes(data)
        manifest = dict(schema="xor-native-dxc/1", release=PIN["release"], architecture=architecture,
                        archive_sha512=expected["sha512"], files=files, deployment=PIN["deployment"])
        (temporary / "component.json").write_text(json.dumps(manifest, ensure_ascii=False, indent=2),
                                                  encoding="utf-8", newline="\n")
        temporary.rename(destination)
        return manifest
    except BaseException:
        # 只清理本次创建且仍在已核父目录中的临时stage；坏归档原件不删除。
        if temporary.exists() and temporary.resolve().parent == destination.parent.resolve():
            shutil.rmtree(temporary)
        raise


def deploy(component, executable, files):
    if not executable.is_file() or executable.suffix.lower() != ".exe":
        raise ValueError("deploy必须指向真实现有exe，不猜构建profile或目标目录")
    destination = executable.resolve().parent / "native/dxc"
    validator = executable.resolve().parent / "dxil.dll"
    validator_item = next(item for item in files if item["name"] == "dxil.dll")
    if validator.exists():
        checked_files(validator.parent, [validator_item])
    existing = destination.exists()
    if existing:
        checked_files(destination, files)
        if (destination / "component.json").read_bytes() != (component / "component.json").read_bytes():
            raise ValueError("已部署组件清单不一致；保旧且拒绝覆盖")
    if not existing:
        destination.parent.mkdir(parents=True, exist_ok=True)
        temporary = Path(tempfile.mkdtemp(prefix=".dxc-deploy-", dir=destination.parent))
        try:
            for name in [item["name"] for item in files] + ["component.json"]:
                shutil.copyfile(component / name, temporary / name)
            checked_files(temporary, files)
            temporary.rename(destination)
        except BaseException:
            if temporary.exists() and temporary.resolve().parent == destination.parent.resolve():
                shutil.rmtree(temporary)
            raise
    if not validator.exists():
        with validator.open("xb") as target, (component / "dxil.dll").open("rb") as source:
            shutil.copyfileobj(source, target)
    checked_files(validator.parent, [validator_item])
    return dict(component=str(destination), validator=str(validator))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--archive", type=Path, required=True, help="固定官方zip；原件保留")
    parser.add_argument("--download", action="store_true", help="显式联网取固定URL，绝不在Cargo中调用")
    parser.add_argument("--architecture", choices=PIN["architectures"], default="x86_64")
    parser.add_argument("--component-root", type=Path, default=HERE.parent / ".tools/native/dxc",
                        help="唯一已准备组件根，可交XOR_DXC_COMPONENT_ROOT；按architecture建立子目录")
    parser.add_argument("--deploy", type=Path, action="append", default=[], help="正式exe；可同时部署App/Runtime")
    args = parser.parse_args()
    if args.download:
        args.archive.parent.mkdir(parents=True, exist_ok=True)
        with urllib.request.urlopen(PIN["archive"]["url"], timeout=60) as response:
            with args.archive.open("xb") as target:
                total = 0
                while chunk := response.read(1024 * 1024):
                    total += len(chunk)
                    if total > PIN["archive"]["bytes"]:
                        raise ValueError("DXC下载超过固定字节数；保留失败原件")
                    target.write(chunk)
    component = args.component_root.resolve() / args.architecture
    manifest = prepare(args.archive, component, args.architecture)
    deployed = [deploy(component, exe, manifest["files"]) for exe in args.deploy]
    print(json.dumps(dict(component=str(component), manifest=manifest, deployed=deployed,
                          product_or_gpu_executed=False), ensure_ascii=False))


if __name__ == "__main__":
    main()
