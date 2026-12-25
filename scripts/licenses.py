"""Reúne las licencias de AxisHub, sus fuentes y las bibliotecas que incluye.

Uso: python scripts/licenses.py <archivo de salida>
"""

import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
TARGET = "x86_64-pc-windows-msvc"


def run(*args):
    return subprocess.run(args, cwd=ROOT, check=True, capture_output=True, text=True, encoding="utf-8").stdout


def main():
    tree = run("cargo", "tree", "--locked", "-p", "axishub", "--target", TARGET, "-e", "normal", "--prefix", "none", "-f", "{p}")
    used = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    metadata = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET))
    out = ["AxisHub", "=" * 70, (ROOT / "LICENSE").read_text(encoding="utf-8")]
    for name in ("Inter", "JetBrainsMono"):
        out += [f"Fuente {name}", "=" * 70, (ROOT / f"assets/fonts/{name}-OFL.txt").read_text(encoding="utf-8")]
    texts = {}
    for package in sorted(metadata["packages"], key=lambda p: p["name"]):
        if (package["name"], "v" + package["version"]) not in used or package["source"] is None:
            continue
        folder = pathlib.Path(package["manifest_path"]).parent
        files = [f for f in sorted(folder.iterdir()) if f.is_file() and f.name.upper().startswith(("LICEN", "COPYING", "NOTICE", "UNLICENSE"))]
        text = "\n\n".join(f.read_text(encoding="utf-8", errors="replace").strip() for f in files)
        label = f"{package['name']} {package['version']} ({package['license'] or 'ver archivo'})"
        texts.setdefault(text or f"Licencia: {package['license']}\n{package['repository'] or ''}", []).append(label)
    for text, names in texts.items():
        out += ["\n".join(names), "=" * 70, text]
    path = pathlib.Path(sys.argv[1])
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n\n".join(out) + "\n", encoding="utf-8-sig")
    print(f"{path}: {sum(map(len, texts.values()))} bibliotecas")


main()
