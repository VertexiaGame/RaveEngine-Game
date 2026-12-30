import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import zipfile


def main(archive: Path) -> None:
    metadata = json.loads(
        subprocess.check_output(
            ["cargo", "metadata", "--locked", "--no-deps", "--format-version", "1"]
        )
    )
    manifest = Path("Cargo.toml").resolve()
    package = next(
        package
        for package in metadata["packages"]
        if Path(package["manifest_path"]) == manifest
    )
    release_dir = Path(metadata["target_directory"]) / "release"
    targets = {
        Path(target["src_path"]).name: target["name"]
        for target in package["targets"]
        if target["kind"] == ["bin"]
    }
    extension = ".exe" if os.name == "nt" else ""
    names = [targets[source] + extension for source in ("studio.rs", "client.rs", "server.rs")]
    entries = [
        (release_dir / name, name)
        for name in names
    ]
    entries.append((Path("LICENSE"), "LICENSE"))
    assets = Path("assets")
    if not assets.is_dir():
        raise FileNotFoundError(assets)
    entries.extend((path, path.as_posix()) for path in sorted(assets.rglob("*")) if path.is_file())
    for path, _ in entries:
        if not path.is_file():
            raise FileNotFoundError(path)

    if archive.suffix == ".zip":
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=3) as package:
            for path, name in entries:
                package.write(path, name)
    else:
        with tarfile.open(
            archive, "w:gz", compresslevel=3, dereference=True, format=tarfile.GNU_FORMAT
        ) as package:
            for path, name in entries:
                package.add(path, name)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
