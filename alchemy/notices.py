"""Collect dependency declarations and license texts. Not a legal clearance."""
import collections
import hashlib
import json
from pathlib import Path
import subprocess as sp
import sys


def client_notices(frontend):
    manifest = frontend / "dist/public/client-licenses.json"
    packages = json.loads(manifest.read_text())
    if not packages:
        raise ValueError("empty Vite license manifest")
    supplements = {}
    for path in sorted(Path(__file__).with_name("licenses").glob("*.json")):
        source = json.loads(path.read_text())
        data = path.with_suffix(".txt").read_bytes()
        if hashlib.sha256(data).hexdigest() != source["sha256"]:
            raise ValueError(f"license checksum mismatch: {path.name}")
        for name in source["packages"]:
            supplements[name, source["identifier"]] = source["url"] + "\n" + data.decode()
    for lib in packages:
        key = f'{lib["name"]}@{lib["version"]}'
        license_id = lib.get("identifier")
        text = (lib.get("text") or "").strip() or supplements.get((key, license_id))
        if not license_id or not text:
            raise ValueError(f"missing client license: {key}")
        yield f"## Vite: {key} · {license_id}\n\n{text}\n"


def collect(frontend, output):
    root = Path(__file__).resolve().parent
    npm = json.loads((frontend / "package-lock.json").read_text())["packages"]
    rust = json.loads(sp.check_output(["cargo", "metadata", "--locked", "--offline", "--format-version", "1",
                                       "--filter-platform", "x86_64-unknown-linux-gnu"], cwd=root))
    counter = collections.Counter()
    client = list(client_notices(frontend))
    with output.open("x", encoding="utf-8") as out:
        counter["Vite"] = len(client)
        print("# Client (Vite)", *client, "# Dependency inventory (broader scope)", sep="\n\n", file=out)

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
