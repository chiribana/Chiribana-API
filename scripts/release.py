"""Generate and independently verify dual-ABI release files (Python 3.11+)."""
import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
import re
import shutil
import tomllib
from zipfile import ZipFile

from release_licenses import ROOT, read_lf

TARGETS = (("arm64", "arm64-v8a", "aarch64", 183), ("x86_64", "x86_64", "x86_64", 62))
REPO = "chiribana/Chiribana-API"
RELEASES = f"https://github.com/{REPO}/releases"
RAW = f"https://raw.githubusercontent.com/{REPO}"
SDK = "Chiribana-Management-SDK-source.zip"
SDK_CARGO = "crates/native-sdk/Cargo.toml"
SUMS = "SHA256SUMS.txt"
LEGACY = {"version": "v0.1", "versionCode": 1}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def verify_elf(data, machine):
    require(len(data) >= 64 and data[:6] == b"\x7fELF\x02\x01"
            and int.from_bytes(data[18:20], "little") == machine,
            f"expected a 64-bit Android ELF, machine {machine}")


def properties(data):
    props = {}
    for row in data.decode().splitlines():
        key, sep, value = row.partition("=")
        require(sep and key and key not in props, f"invalid or duplicate property: {key}")
        props[key] = value
    require(props.get("id") == "chiribana_api", "unexpected module id")
    require(re.fullmatch(r"v[0-9]+(?:\.[0-9]+){1,2}", props.get("version", "")), "invalid version")
    code = props.get("versionCode", "")
    require(re.fullmatch(r"[1-9][0-9]{0,9}", code) and int(code) <= 2147483647, "invalid versionCode")
    props["versionCode"] = int(code)
    return props


def feed_url(name):
    return f"{RELEASES}/latest/download/update-{name}.json"


def module_prop(name):
    data = read_lf(ROOT / "module.prop")
    require("updateJson" not in properties(data), "module.prop must not set a shared updateJson")
    return data.rstrip(b"\n") + f"\nupdateJson={feed_url(name)}\n".encode()


def installer(abi):
    data = read_lf(ROOT / "customize.sh")
    require(data.count(b"@ABI@") == 1, "expected one installer ABI placeholder")
    return data.replace(b"@ABI@", abi.encode())


def sdk_version(data):
    package = tomllib.loads(data.decode())["package"]
    require(package["name"] == "chiribana-native" and
            re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", package["version"]), "invalid SDK identity")
    return package["version"]


def check_sources():
    frozen = LEGACY | {"zipUrl": f"{RELEASES}/download/v0.1/Chiribana-API-arm64.zip",
                       "changelog": f"{RELEASES}/tag/v0.1"}
    require(json.loads(read_lf(ROOT / "update.json")) == frozen, "legacy update.json must stay frozen")
    props = properties(module_prop("arm64"))
    check_upgrade(LEGACY, props)
    protocol = read_lf(ROOT / "APIVERSION").strip()
    contract = read_lf(ROOT / "crates/core/src/contract.rs")
    require(protocol == b"1" and re.findall(rb"(?m)^pub const API_VERSION: u32 = (\d+);$", contract)
            == [protocol], "APIVERSION disagrees with v1 contract")
    sdk_version(read_lf(ROOT / SDK_CARGO))


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def encode(obj):
    return (json.dumps(obj, indent=2, ensure_ascii=False) + "\n").encode()


def inspect_zip(z):
    names = z.namelist()
    require(len({n.casefold() for n in names}) == len(names) and not z.testzip(),
            f"duplicate entry or CRC failure in {z.filename}")


def metadata(folder, *, building=False):
    """Derive expected sidecars from ZIP contents, including for historical builds."""
    hashes, files, modules = {}, {}, {}
    version = None
    for name, abi, _, machine in TARGETS:
        filename = f"Chiribana-API-{name}.zip"
        path = folder / filename
        with ZipFile(path) as z:
            inspect_zip(z)
            props = properties(z.read("module.prop"))
            current = {key: props[key] for key in LEGACY}
            require(version is None or version == current, "different module versions across ABIs")
            version = current
            require(z.read("APIVERSION").strip() == b"1", "incompatible API protocol")
            require([p for p in z.namelist() if p.startswith("zygisk/")] == [f"zygisk/{abi}.so"],
                    f"wrong library path for {name}")
            for entry in ("bin/chiribana-api", f"zygisk/{abi}.so"):
                verify_elf(z.read(entry), machine)
            for entry in ("bin/chiribana-api", "customize.sh"):
                require(z.getinfo(entry).external_attr >> 16 & 0o111, f"not executable: {entry}")
            if version == LEGACY:
                require(not building and props["updateJson"] == f"{RAW}/main/update.json",
                        "unexpected legacy release")
            else:
                check_upgrade(LEGACY, version)
                require(props["updateJson"] == feed_url(name), f"wrong update channel for {name}")
                require(re.findall(rb"(?m)^package_abi='([^']+)'$", z.read("customize.sh"))
                        == [abi.encode()], f"wrong installer ABI for {name}")
            if building:
                require(z.read("module.prop") == module_prop(name)
                        and z.read("customize.sh") == installer(abi), "stale package sources")
        hashes[filename] = digest(path)
        modules[abi] = {"file": filename, "sha256": hashes[filename], "updateJson": props["updateJson"]}
        if version != LEGACY:
            tag = version["version"]
            files[f"update-{name}.json"] = encode(version | {
                "zipUrl": f"{RELEASES}/download/{tag}/{filename}",
                "changelog": f"{RAW}/{tag}/docs/RELEASES.md",
            })

    with ZipFile(folder / SDK) as z:
        inspect_zip(z)
        sdk = sdk_version(z.read(SDK_CARGO))
        if building:
            require(sdk == sdk_version(read_lf(ROOT / SDK_CARGO)), "stale SDK version")
    hashes[SDK] = digest(folder / SDK)
    manifest = version | {"id": "chiribana_api", "apiVersion": 1, "modules": modules,
                          "sdk": {"file": SDK, "version": sdk, "sha256": hashes[SDK]}}
    if version != LEGACY:
        files["release.json"] = encode(manifest)
    hashes.update({name: sha256(data).hexdigest() for name, data in files.items()})
    files[SUMS] = "".join(f"{h}  {n}\n" for n, h in sorted(hashes.items())).encode()
    return manifest, files


def generate(folder):
    check_sources()
    _, files = metadata(folder, building=True)
    for name, data in files.items():
        (folder / name).write_bytes(data)
    verify(folder)


def verify(folder):
    manifest, expected = metadata(folder)
    for name, data in expected.items():
        require((folder / name).read_bytes() == data, f"release mismatch: {name}")
    if manifest["versionCode"] == 1:
        for name in ("release.json", "update-arm64.json", "update-x86_64.json"):
            require(not (folder / name).exists(), "unexpected metadata for legacy ZIPs")
    return manifest


def check_upgrade(old, new):
    require(new["versionCode"] > old["versionCode"] and new["version"] != old["version"],
            "a release needs a higher versionCode and a new tag")


def archive(folder, destination, previous):
    current = verify(folder)
    check_upgrade(verify(previous), current)
    destination.mkdir(exist_ok=False)
    names = [entry["file"] for entry in current["modules"].values()]
    for name in (*names, SDK, "release.json", "update-arm64.json", "update-x86_64.json"):
        shutil.copyfile(folder / name, destination / name)
    shutil.copyfile(folder / SUMS, destination / SUMS)
    require(verify(destination) == current, "archive copy differs from candidate")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--previous", type=Path, help="verify upgrade from this archived release")
    parser.add_argument("--archive", type=Path, help="copy into a new directory after upgrade checks")
    args = parser.parse_args()
    if args.archive:
        if not args.previous:
            parser.error("--archive requires --previous")
        archive(args.folder, args.archive, args.previous)
    elif args.previous:
        check_upgrade(verify(args.previous), verify(args.folder))
    print(encode(verify(args.folder)).decode())
