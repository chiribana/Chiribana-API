"""Build the passive v4 observer and package prebuilt Android CLI binaries."""
import os
from pathlib import Path
import platform
import stat
import subprocess
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

import release_licenses
import release
from release import TARGETS, verify_elf

ROOT = Path(__file__).resolve().parents[1]


def build(toolchain, notices, name, abi, arch, machine):
    triple = arch + "-linux-android"
    binary = ROOT / "target" / triple / "release" / "chiribana-api"
    out = ROOT / "dist"
    out.mkdir(exist_ok=True)
    lib = out / (abi + ".so")
    ext = ".exe" if os.name == "nt" else ""
    subprocess.run([
        toolchain / ("clang++" + ext), "--target=" + triple + "26", "-shared", "-std=c++17",
        "-Os", "-Wall", "-Wextra", "-Werror", "-fPIC", "-fvisibility=hidden", "-fno-exceptions",
        "-fno-rtti", "-nostdlib++", "-fno-threadsafe-statics", "-Wl,-z,max-page-size=16384",
        "-Wl,--no-undefined", ROOT / "zygisk-sdk/observer.cpp", "-o", lib,
    ], check=True)
    exports = subprocess.check_output([toolchain / ("llvm-nm" + ext), "-D", "--defined-only", lib])
    if not any(row.split()[-2:] == [b"T", b"zygisk_module_entry"] for row in exports.splitlines()):
        raise RuntimeError("missing Zygisk entry point")
    package_module(out, notices, name, binary, lib, machine)


def package_module(out, notices, name, binary, lib, machine):
    abi = next((abi for label, abi, _, elf in TARGETS if label == name and elf == machine), None)
    if not abi or lib.name != abi + ".so":
        raise ValueError(f"inconsistent package target for {name}")
    paths = {p: ROOT / p for p in ("module.prop", "APIVERSION", "customize.sh", "README.md",
                                  *release_licenses.PROJECT_FILES)}
    paths.update(notices)
    for folder in ("docs", "webroot"):
        for path in sorted((ROOT / folder).rglob("*")):
            if path.is_file():
                paths[path.relative_to(ROOT).as_posix()] = path
    paths["bin/chiribana-api"] = binary
    paths["zygisk/" + lib.name] = lib
    archive = out / f"Chiribana-API-{name}.zip"
    with ZipFile(archive, "w") as z:
        for path, source in paths.items():
            if path == "module.prop":
                data = release.module_prop(name)
            elif path == "customize.sh":
                data = release.installer(abi)
            elif source in (binary, lib):
                data = source.read_bytes()
                verify_elf(data, machine)
            elif (source.suffix in (".sh", ".prop", ".md", ".html") or path == "APIVERSION"
                  or path in release_licenses.PROJECT_FILES or path in notices):
                data = release_licenses.read_lf(source)
            else:
                data = source.read_bytes()
            info = ZipInfo(path)
            info.create_system = 3
            mode = 0o755 if path in ("bin/chiribana-api", "customize.sh") else 0o644
            info.external_attr = (stat.S_IFREG | mode) << 16
            z.writestr(info, data, compress_type=ZIP_DEFLATED)
    with ZipFile(archive) as z:
        if z.testzip() or any("\\" in p for p in z.namelist()) or not (z.getinfo("bin/chiribana-api").external_attr >> 16 & 0o111):
            raise RuntimeError("invalid module archive")
    release_licenses.verify_archive(archive, notices)
    print(archive.name, archive.stat().st_size)


def build_sdk():
    """Standalone sources and project notices, without Android toolchain files."""
    paths = [
        *release_licenses.PROJECT_FILES,
        "crates/native-sdk/src/requests.rs",
        "android-sdk/src/main/java/org/chiribana/api/native/ChiribanaRequests.kt",
        "docs/REQUESTS.md",
        "crates/native-sdk/Cargo.toml", "crates/native-sdk/src/lib.rs", "crates/native-sdk/src/typed.rs",
        "android-sdk/src/main/java/org/chiribana/api/native/ChiribanaNative.kt",
        "android-sdk/src/main/java/org/chiribana/api/native/ChiribanaTyped.kt",
        "spec/commands.json", "spec/responses.json", "docs/RESPONSES.md", "docs/RESPONSES-REFERENCE.md",
    ]
    archive = ROOT / "dist/Chiribana-Management-SDK-source.zip"
    archive.parent.mkdir(exist_ok=True)
    with ZipFile(archive, "w") as z:
        for path in paths:
            info = ZipInfo(path)
            info.create_system = 3
            info.external_attr = (stat.S_IFREG | 0o644) << 16
            data = release_licenses.read_lf(ROOT / path)
            z.writestr(info, data, compress_type=ZIP_DEFLATED)
    with ZipFile(archive) as z:
        if z.testzip() or z.namelist() != paths:
            raise RuntimeError("invalid management SDK archive")
    release_licenses.verify_archive(archive)
    print(archive.name, archive.stat().st_size)


if __name__ == "__main__":
    release.check_sources()
    release_licenses.check_source()
    ndk = Path(os.getenv("ANDROID_NDK_HOME") or os.environ["ANDROID_NDK_ROOT"])
    notices = release_licenses.android_files(ndk)
    host = {"Windows": "windows", "Linux": "linux", "Darwin": "darwin"}[platform.system()]
    for target in TARGETS:
        build(ndk / "toolchains/llvm/prebuilt" / (host + "-x86_64") / "bin", notices, *target)
    build_sdk()
    release.generate(ROOT / "dist")
