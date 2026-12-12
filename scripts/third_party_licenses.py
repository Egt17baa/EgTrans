#!/usr/bin/env python3
"""Genera los avisos de licencias de terceros que se incluyen en la app.

Uso: python3 scripts/third_party_licenses.py
Escribe android/app/src/main/assets/licenses/third_party.txt a partir de las
dependencias Rust que se compilan en la librería (cargo metadata) más una lista
fija de las dependencias Android.
"""
import json
import pathlib
import subprocess

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "android/app/src/main/assets/licenses/third_party.txt"
LICENSE_NAMES = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "LICENSE-MIT", "LICENSE-APACHE", "LICENSE-BSD", "UNLICENSE")

ANDROID = [
    ("AndroidX (todas las bibliotecas androidx.*: core, activity, lifecycle, navigation, datastore, work, room, sqlite, startup, tracing, concurrent-futures…)", "Apache-2.0", "https://developer.android.com/jetpack/androidx"),
    ("Guava ListenableFuture (com.google.guava:listenablefuture)", "Apache-2.0", "https://github.com/google/guava"),
    ("JSpecify (anotaciones de nulabilidad)", "Apache-2.0", "https://jspecify.dev"),
    ("Jetpack Compose y Material 3", "Apache-2.0", "https://developer.android.com/jetpack/compose"),
    ("Kotlin y kotlinx.coroutines", "Apache-2.0", "https://kotlinlang.org"),
    ("MapLibre Native para Android", "BSD-2-Clause", "https://github.com/maplibre/maplibre-native"),
    ("JNA (Java Native Access)", "Apache-2.0 (elegida de Apache-2.0 / LGPL-2.1+)", "https://github.com/java-native-access/jna"),
]


def normal_deps():
    """Paquetes enlazados en la librería (sin dependencias de desarrollo ni de build)."""
    tree = subprocess.run(
        ["cargo", "tree", "--target", "aarch64-linux-android", "-e", "normal", "--prefix", "none", "-f", "{p}"],
        cwd=ROOT / "core", capture_output=True, text=True, check=True,
    ).stdout
    keep = set()
    for line in tree.splitlines():
        parts = line.split()
        if len(parts) >= 2:
            keep.add((parts[0], parts[1].lstrip("v")))
    return keep


def main():
    meta = json.loads(subprocess.run(
        ["cargo", "metadata", "--format-version", "1"],
        cwd=ROOT / "core", capture_output=True, text=True, check=True,
    ).stdout)
    keep = normal_deps()
    out = ["AVISOS DE LICENCIAS DE TERCEROS — EgTrans", "=" * 60, ""]
    out.append("Dependencias Android")
    out.append("-" * 60)
    for name, lic, url in ANDROID:
        out.append(f"{name}\n  Licencia: {lic}\n  {url}\n")
    out.append("")
    out.append("Dependencias Rust del núcleo (egtrans-core)")
    out.append("-" * 60)
    for p in sorted(meta["packages"], key=lambda p: p["name"]):
        if (p["name"], p["version"]) not in keep or p["name"] == "egtrans-core":
            continue
        out.append(f"\n### {p['name']} {p['version']} — {p.get('license') or 'ver fichero'}")
        if p.get("repository"):
            out.append(p["repository"])
        pkg_dir = pathlib.Path(p["manifest_path"]).parent
        texts = []
        for f in sorted(pkg_dir.iterdir()):
            if f.is_file() and f.name.upper().startswith(LICENSE_NAMES):
                texts.append(f"--- {f.name} ---\n" + f.read_text(errors="replace").strip())
        out.extend(texts or ["(Sin fichero de licencia en el paquete; licencia SPDX indicada arriba.)"])
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text("\n".join(out) + "\n", encoding="utf-8")
    print(f"{OUT.relative_to(ROOT)}: {len(keep)} paquetes Rust")


if __name__ == "__main__":
    main()
