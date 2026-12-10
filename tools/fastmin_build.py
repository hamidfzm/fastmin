"""PEP 517 build backend for fastmin, standard library only.

Builds the Rust C ABI library with cargo and packs it next to the ctypes
wrapper in a ``py3-none-<platform>`` wheel: one wheel per platform serves
every Python 3 version, including free-threaded builds.
"""

import base64
import hashlib
import io
import os
import shutil
import subprocess
import sys
import sysconfig
import tarfile
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LIB = {"win32": "fastmin.dll", "darwin": "libfastmin.dylib"}.get(
    sys.platform, "libfastmin.so")
SDIST_INCLUDE = ["Cargo.toml", "Cargo.lock", "pyproject.toml", "README.md",
                 "LICENSE", "LICENSE-minify-html", "crates", "python", "tools"]


def _project():
    return tomllib.loads((ROOT / "pyproject.toml").read_text())["project"]


def _metadata():
    p = _project()
    lines = [
        "Metadata-Version: 2.4",
        f"Name: {p['name']}",
        f"Version: {p['version']}",
        f"Summary: {p['description']}",
        f"License-Expression: {p['license']}",
        *(f"License-File: {f}" for f in p["license-files"]),
        f"Requires-Python: {p['requires-python']}",
        *(f"Classifier: {c}" for c in p["classifiers"]),
        "Description-Content-Type: text/markdown",
        "",
        (ROOT / p["readme"]).read_text(),
    ]
    return "\n".join(lines)


def _platform_tag():
    return sysconfig.get_platform().replace("-", "_").replace(".", "_")


def _cargo_build():
    cargo = shutil.which("cargo")
    if not cargo:
        raise RuntimeError("fastmin: building from source needs Rust's cargo "
                           "on PATH (https://rustup.rs)")
    target = ROOT / "target" / "wheel"
    subprocess.run([cargo, "build", "--release", "--locked", "-p", "fastmin-ffi",
                    "--target-dir", str(target)], cwd=ROOT, check=True)
    return target / "release" / LIB


def _record_line(name, data):
    digest = base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=")
    return f"{name},sha256={digest.decode()},{len(data)}"


def get_requires_for_build_wheel(config_settings=None):
    return []


def get_requires_for_build_sdist(config_settings=None):
    return []


def build_wheel(wheel_directory, config_settings=None, metadata_directory=None):
    p = _project()
    name, version = p["name"], p["version"]
    tag = f"py3-none-{_platform_tag()}"
    dist_info = f"{name}-{version}.dist-info"
    files = {}
    for src in sorted((ROOT / "python" / "fastmin").glob("*.py")):
        files[f"fastmin/{src.name}"] = src.read_bytes()
    files[f"fastmin/{LIB}"] = _cargo_build().read_bytes()
    for lic in p["license-files"]:
        files[f"{dist_info}/licenses/{lic}"] = (ROOT / lic).read_bytes()
    files[f"{dist_info}/METADATA"] = _metadata().encode()
    files[f"{dist_info}/WHEEL"] = (
        "Wheel-Version: 1.0\nGenerator: fastmin_build\n"
        f"Root-Is-Purelib: false\nTag: {tag}\n").encode()
    record = [_record_line(n, d) for n, d in files.items()]
    record.append(f"{dist_info}/RECORD,,")
    files[f"{dist_info}/RECORD"] = ("\n".join(record) + "\n").encode()

    wheel_name = f"{name}-{version}-{tag}.whl"
    with zipfile.ZipFile(Path(wheel_directory) / wheel_name, "w",
                         zipfile.ZIP_DEFLATED) as zf:
        for n, d in files.items():
            info = zipfile.ZipInfo(n, date_time=(1980, 1, 1, 0, 0, 0))
            info.external_attr = (0o755 if n.endswith(LIB) else 0o644) << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            zf.writestr(info, d)
    return wheel_name


def build_sdist(sdist_directory, config_settings=None):
    p = _project()
    base = f"{p['name']}-{p['version']}"
    out = Path(sdist_directory) / f"{base}.tar.gz"

    def skip(info):
        parts = Path(info.name).parts
        if "__pycache__" in parts or "target" in parts:
            return None
        info.uid = info.gid = 0
        info.uname = info.gname = ""
        info.mtime = 0
        return info

    with tarfile.open(out, "w:gz") as tf:
        for item in SDIST_INCLUDE:
            tf.add(ROOT / item, arcname=f"{base}/{item}", filter=skip)
        pkg_info = _metadata().encode()
        info = tarfile.TarInfo(f"{base}/PKG-INFO")
        info.size = len(pkg_info)
        tf.addfile(info, io.BytesIO(pkg_info))
    return out.name


if __name__ == "__main__":
    # `python tools/fastmin_build.py [outdir]` builds a wheel without pip.
    outdir = sys.argv[1] if len(sys.argv) > 1 else str(ROOT / "dist")
    os.makedirs(outdir, exist_ok=True)
    print(build_wheel(outdir))
