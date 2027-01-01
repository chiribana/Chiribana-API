"""Compile the SDK smoke runners from locally cached Kotlin dependencies."""
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
CACHE = Path(os.environ.get("GRADLE_USER_HOME", Path.home() / ".gradle")) / "caches/modules-2/files-2.1"


def jar(name, version, group="org.jetbrains.kotlin"):
    folder = CACHE / group / name / version
    match = next(folder.glob(f"*/{name}-{version}.jar"), None)
    if not match:
        raise FileNotFoundError(f"Missing cached dependency {group}:{name}:{version} in {folder}")
    return match


def main():
    java = Path(os.environ["JAVA_HOME"]) / "bin" / ("java.exe" if os.name == "nt" else "java")
    sdk = Path(os.environ["ANDROID_HOME"])
    platform = sdk / "platforms" / os.getenv("SMOKE_PLATFORM", "android-34") / "android.jar"
    d8 = sdk / "build-tools" / os.getenv("SMOKE_BUILD_TOOLS", "37.0.0") / "lib/d8.jar"
    compiler = [jar("kotlin-" + name, "2.4.0") for name in
                ("compiler-embeddable", "build-tools-api", "stdlib", "script-runtime", "daemon-embeddable")]
    compiler += [jar("kotlin-reflect", "1.6.10"), jar("kotlinx-coroutines-core-jvm", "1.8.0", "org.jetbrains.kotlinx"),
                 jar("annotations", "23.0.0", "org.jetbrains")]
    stdlib = jar("kotlin-stdlib", "2.2.10")
    target = ROOT / "target"
    target.mkdir(exist_ok=True)
    classes = target / "management.jar"
    dex = target / "management-dex.jar"
    subprocess.run([java, "-cp", os.pathsep.join(map(str, compiler)), "org.jetbrains.kotlin.cli.jvm.K2JVMCompiler",
                    "-language-version", "2.2", "-no-stdlib", "-no-reflect", "-classpath",
                    os.pathsep.join(map(str, (stdlib, platform))), "-d", classes,
                    *sorted((ROOT / "android-sdk/src").rglob("*.kt"))], check=True)
    subprocess.run([java, "-cp", d8, "com.android.tools.r8.D8", "--min-api", "26",
                    "--lib", platform, "--output", dex, classes, stdlib], check=True)
    print(dex)


if __name__ == "__main__":
    main()
