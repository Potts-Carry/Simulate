#!/usr/bin/env python3
"""Put Microsoft's DirectX shader compiler, with its notices, into a folder.

    python3 scripts/fetch-dxc.py <folder>

On Windows without Vulkan, Simulate draws with DirectX 12, and the compiler that Windows has built
in can't compile the shaders of the clouds. wgpu takes `dxcompiler.dll` instead when it is beside
the program or on the path.

`dxil.dll` of the same download is left out. One of the licences there demands terms of the end
user, and it seems to be for that library; the project itself is under an open-source licence.
"""

from __future__ import annotations

import argparse
import hashlib
import io
import platform
import urllib.request
import zipfile
from pathlib import Path

PROJECT = "microsoft/DirectXShaderCompiler"
TAG = "v1.9.2609"
ARCHIVE = (
    f"https://github.com/{PROJECT}/releases/download/{TAG}/dxc_2026_09_29.zip",
    "ad31b1fc8443175d204f77a611fdb3ef2ec42759bdc2f1167368de24a4a7e7f1",
)
# Named by the project's readme, but missing from the download.
NOTICES = {
    "LICENSE.txt": (
        f"https://raw.githubusercontent.com/{PROJECT}/{TAG}/LICENSE.TXT",
        "27a49e35d1da96eba18fba54bc882667ff0ff8c0254f16f2b6e165d605ba7df8",
    ),
    "ThirdPartyNotices.txt": (
        f"https://raw.githubusercontent.com/{PROJECT}/{TAG}/ThirdPartyNotices.txt",
        "19512a5d0a015ef16d167272c164da49a604614a786206212a80ad486ed0be6d",
    ),
}
ARCHIVE_NOTICES = ("LICENCE-MIT.txt", "LICENSE-LLVM.txt", "LICENSE-MS.txt")
FOLDERS = {"amd64": "x64", "x86_64": "x64", "arm64": "arm64", "aarch64": "arm64"}


def fetch(source: tuple[str, str]) -> bytes:
    url, expected = source
    with urllib.request.urlopen(url, timeout=120) as answer:
        data = answer.read()
    found = hashlib.sha256(data).hexdigest()
    if found != expected:
        raise SystemExit(f"fetch-dxc: {url} has the checksum {found}, not {expected}")
    return data


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("folder", type=Path)
    folder = parser.parse_args().folder
    machine = FOLDERS.get(platform.machine().lower())
    if machine is None:
        raise SystemExit(f"fetch-dxc: there is no compiler for {platform.machine()}")

    files = {name: fetch(source) for name, source in NOTICES.items()}
    with zipfile.ZipFile(io.BytesIO(fetch(ARCHIVE))) as archive:
        library = archive.read(f"bin/{machine}/dxcompiler.dll")
        files |= {name: archive.read(name) for name in ARCHIVE_NOTICES}

    notices = folder / "dxcompiler-notices"
    notices.mkdir(parents=True, exist_ok=True)
    for name, data in files.items():
        (notices / name).write_bytes(data)
    (folder / "dxcompiler.dll").write_bytes(library)
    print(f"fetch-dxc: dxcompiler.dll of {TAG} and its notices are in {folder}")


if __name__ == "__main__":
    main()
