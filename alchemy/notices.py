"""Collect dependency declarations and license texts. Not a legal clearance."""
import collections
import json
from pathlib import Path
import subprocess as sp
import sys


def collect(frontend, output):
    root = Path(__file__).resolve().parent
    npm = json.loads((frontend / "package-lock.json").read_text())["packages"]
    rust = json.loads(sp.check_output(["cargo", "metadata", "--locked", "--offline", "--format-version", "1",
                                       "--filter-platform", "x86_64-unknown-linux-gnu"], cwd=root))
    counter = collections.Counter()
    with output.open("x", encoding="utf-8") as out:
        def record(kind, label, version, license_id, folder):
            counter[kind] += 1
            print(f"\n## {kind}: {label} {version} · {license_id or 'REVIEW'}", file=out)
            if not license_id:
                counter["missing declaration"] += 1
            found = False
            if folder.is_dir():
                for f in sorted(folder.iterdir()):
                    if (f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE"))
                            and f.is_file() and not f.is_symlink()):
                        print(f"\n{f.name}\n", f.read_text(errors="replace"), file=out)
                        found = True
            if not found:
                counter["missing text"] += 1
                print("REVIEW: no local top-level license text", file=out)
        for lib in sorted(rust["packages"], key=lambda x: (x["name"], x["version"])):
            if lib["source"]:
                record("Cargo", lib["name"], lib["version"], lib["license"], Path(lib["manifest_path"]).parent)
        for key, lib in sorted(npm.items()):
            if not key or lib.get("dev"):
                continue
            folder = (frontend / key).resolve()
            if not folder.is_relative_to((frontend / "node_modules").resolve()):
                raise ValueError("unexpected npm path")
            if folder.is_dir():
                record("npm", key.split("node_modules/")[-1], lib.get("version"), lib.get("license"), folder)
    print(dict(counter))


if __name__ == "__main__":
    collect(Path(sys.argv[1]), Path(sys.argv[2]))
