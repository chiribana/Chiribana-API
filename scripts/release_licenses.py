"""Reproduce the v1 notices from locked Cargo sources and verify release ZIPs."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
INVENTORY = "THIRD_PARTY_NOTICES.md"
PROJECT_FILES = ("LICENSE", "NOTICE", INVENTORY)
APACHE_SHA256 = "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30"
CRATES_IO = "registry+https://github.com/rust-lang/crates.io-index"
TARGETS = ("aarch64-linux-android", "x86_64-linux-android")


def cargo(*args):
    return subprocess.check_output(
        ["cargo", *args, "--locked", "--offline", "--color", "never"], cwd=ROOT, encoding="utf-8"
    )


def normal_deps(target):
    tree = cargo("tree", "-p", "chiribana-cli", "--target", target, "--edges",
                 "normal,no-proc-macro", "--prefix", "none", "--format", "{p}")
    return set(re.findall(r"(?m)^(\S+) v(\S+)", tree))


def crate_notices(package):
    """Choose MIT only where explicitly offered. Include additional obligations."""
    expression = package["license"]
    if expression not in {
        "MIT", "MIT OR Apache-2.0", "MIT/Apache-2.0", "Unlicense OR MIT",
        "(MIT OR Apache-2.0) AND Unicode-3.0",
    } or package["license_file"] or package["source"] != CRATES_IO:
        raise ValueError(f"review license and origin of {package['name']} {expression}")
    folder = Path(package["manifest_path"]).parent
    mit = folder / "LICENSE-MIT"
    if not mit.exists():
        mit = folder / "LICENSE"
    if "Permission is hereby granted" not in mit.read_text(encoding="utf-8"):
        raise ValueError(f"missing MIT text in {mit}")
    files = [mit]
    if "Unicode-3.0" in expression:
        files.append(folder / "LICENSE-UNICODE")
    for path in sorted(folder.iterdir()):
        if path.name.upper().startswith(("NOTICE", "COPYING", "COPYRIGHT", "UNLICENSE")):
            files.append(path)
    for path in files:
        body = path.read_text(encoding="utf-8").rstrip("\n")
        if not body or (path.name == "LICENSE-UNICODE" and "UNICODE LICENSE V3" not in body):
            raise ValueError(f"invalid license in {path}")
        yield path.name, body
    # Some crates retain separate attribution inside individual source files.
    for path in sorted((folder / "src").rglob("*.rs"), key=lambda p: p.as_posix()):
        src = path.read_text(encoding="utf-8")
        if not re.search(r"(?im)^//[^\n]*\bcopyright\b", src):
            continue
        for block in re.findall(r"(?m)(?:^//[^\n]*(?:\n|$))+", src):
            if re.search(r"\bcopyright\b", block, re.I):
                yield path.relative_to(folder).as_posix(), block.rstrip("\n")


def render():
    metadata = json.loads(cargo("metadata", "--format-version=1"))
    normal = [normal_deps(target) for target in TARGETS]
    rows, texts = [], {}
    for pkg in sorted(metadata["packages"], key=lambda p: (p["name"], p["version"])):
        name, version = pkg["name"], pkg["version"]
        if pkg["id"] in metadata["workspace_members"]:
            if pkg["license"] != "Apache-2.0":
                raise ValueError(f"review v1 project license for {name}")
            continue
        scope = [label for label, deps in zip(("arm64", "x86_64"), normal)
                 if (name, version) in deps]
        role = "、".join(scope) or "其他依赖"
        link = f"https://crates.io/crates/{name}/{version}"
        refs = []
        for filename, body in crate_notices(pkg):
            index, origins = texts.setdefault(body, (len(texts) + 1, []))
            origins.append(f"- {name} {version} · `{filename}`")
            refs.append(f"[{index}](#notice-{index})")
        rows.append(f"| [{name}]({link}) | {version} | {pkg['license']} | {role} | {' '.join(refs)} |")
    header = (ROOT / "zygisk-sdk/zygisk.hpp").read_text(encoding="utf-8")
    credit, end, _ = header.partition("*/")
    if not credit.startswith("/* Copyright") or "Permission to use" not in credit or not end:
        raise ValueError("review zygisk.hpp attribution")
    lines = [
        "# Chiribana API v1 第三方声明", "",
        "本清单由 `scripts/release_licenses.py` 生成，供仓库和各发行包共同查阅。",
        "第三方材料保留原作者的授权。[项目许可](LICENSE)适用于项目原创部分。", "",
        "## 适用范围", "",
        "- Android 安装包包含 CLI 和诊断组件。Rust 标准库与 Android NDK 的声明另见包内 `licenses/`。",
        "- 管理 SDK 源码包仅提供项目源码、规范和说明。Rust SDK 声明 `serde_json = \"1\"`，未附带依赖源码、标准头文件或二进制。下游构建需核对自身解析出的版本。",
        "- 本清单不涵盖用户另行安装的模块或外置运行时。", "",
        "## 标准 Zygisk API 头文件", "",
        "以下原始声明取自仓库 `zygisk-sdk/zygisk.hpp`，对应 Android 诊断组件使用的头文件。", "",
        "```text", credit + end, "```", "",
        "## Cargo.lock 外部依赖", "",
        "表中保留各包的原始许可表达式。架构列按 CLI 的常规依赖树统计，排除构建依赖和过程宏。",
        "“其他依赖”表示不在这两棵常规依赖树中。依赖树不能证明每项代码都链接进了最终二进制。", "",
        "| 包与来源 | 锁定版本 | 上游许可 | 常规依赖适用架构 | 声明 |",
        "| --- | --- | --- | --- | --- |", *rows, "",
        "## 原始许可与署名", "",
        "对提供多种可选许可的 crate，本发行选择 MIT。另保留 Unicode 数据许可及适用的附加声明。",
        "相同正文只列一次，每段前列出对应的包、版本和原文件名。", "",
    ]
    for body, (index, origins) in texts.items():
        lines.extend([f"### Notice {index}", "", *origins, "", "```text", body, "```", ""])
    return "\n".join(lines)


def check_source(write=False):
    if sha256(read_lf(ROOT / "LICENSE")).hexdigest() != APACHE_SHA256:
        raise ValueError("expected the complete Apache-2.0 LICENSE")
    author = next(line[7:] for line in (ROOT / "module.prop").read_text(encoding="utf-8").splitlines()
                  if line.startswith("author="))
    notice = (ROOT / "NOTICE").read_text(encoding="utf-8")
    if not author or author not in notice or INVENTORY not in notice:
        raise ValueError("review project NOTICE and module.prop attribution")
    expected = render().encode("utf-8")
    if write:
        (ROOT / INVENTORY).write_bytes(expected)
    if read_lf(ROOT / INVENTORY) != expected:
        raise ValueError(f"stale {INVENTORY}, review dependencies then run --write")


def read_lf(path):
    return path.read_bytes().replace(b"\r\n", b"\n")


def android_files(ndk):
    sysroot = subprocess.check_output(["rustc", "--print", "sysroot"], encoding="utf-8").strip()
    return {
        "licenses/rust/COPYRIGHT-library.html": Path(sysroot) / "share/doc/rust/COPYRIGHT-library.html",
        "licenses/android/NOTICE": ndk / "NOTICE",
        "licenses/android/NOTICE.toolchain": ndk / "NOTICE.toolchain",
    }


def verify_archive(archive, extra=None):
    expected = {name: ROOT / name for name in PROJECT_FILES}
    expected.update(extra or {})
    with ZipFile(archive) as z:
        names = z.namelist()
        if len(set(name.casefold() for name in names)) != len(names):
            raise ValueError(f"duplicate archive entry in {archive}")
        for name, path in expected.items():
            data = read_lf(path)
            if not data.strip() or name not in names or z.read(name) != data:
                raise ValueError(f"{archive} has missing or incorrect {name}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--write", action="store_true", help="regenerate third-party notices")
    mode.add_argument("--archives", type=Path, help="check ZIPs with the original Rust and NDK versions")
    args = parser.parse_args()
    check_source(args.write)
    print("v1 license and third-party notices verified")
    if args.archives:
        files = android_files(Path(os.getenv("ANDROID_NDK_HOME") or os.environ["ANDROID_NDK_ROOT"]))
        for arch in ("arm64", "x86_64"):
            verify_archive(args.archives / f"Chiribana-API-{arch}.zip", files)
        verify_archive(args.archives / "Chiribana-Management-SDK-source.zip")
        print("License files verified in both Android ZIPs and the management SDK ZIP")
