"""Regenera THIRD_PARTY_NOTICES.md con las licencias de lo que incluyen los ejecutables.

Uso, desde la raíz del proyecto: python scripts/avisos.py
Lee los archivos de licencia de los paquetes que Cargo ya descargó. No usa internet.
"""

import json
import re
import subprocess
from collections import defaultdict
from pathlib import Path

TARGETS = ["x86_64-pc-windows-msvc", "x86_64-pc-windows-gnu"]
NAMES = re.compile(r"^(licen[sc]e|copying|copyright|notice|unlicense)", re.I)


def shipped():
    """Paquetes enlazados en Windows, sin los que solo intervienen al compilar."""
    found = {}
    for target in TARGETS:
        data = json.loads(
            subprocess.run(
                ["cargo", "metadata", "--format-version=1", "--locked", "--filter-platform", target],
                check=True,
                capture_output=True,
                encoding="utf-8",
            ).stdout
        )
        packages = {p["id"]: p for p in data["packages"]}
        nodes = {n["id"]: n for n in data["resolve"]["nodes"]}
        root = data["resolve"]["root"]
        pending, seen = [root], set()
        while pending:
            current = pending.pop()
            if current in seen:
                continue
            seen.add(current)
            for dep in nodes[current]["deps"]:
                normal = any(kind["kind"] is None for kind in dep["dep_kinds"])
                macro = any("proc-macro" in t["kind"] for t in packages[dep["pkg"]]["targets"])
                if normal and not macro:
                    pending.append(dep["pkg"])
        found |= {i: packages[i] for i in seen if i != root}
    return sorted(found.values(), key=lambda p: (p["name"], p["version"]))


def files(package):
    folder = Path(package["manifest_path"]).parent
    paths = [p for p in folder.iterdir() if p.is_file() and NAMES.match(p.name)]
    if package.get("license_file"):
        extra = folder / package["license_file"]
        if extra.is_file() and extra not in paths:
            paths.append(extra)
    texts = {p.name: p.read_text("utf-8", "replace").replace("\r\n", "\n").strip("\n") for p in sorted(paths)}
    # Si se puede elegir MIT, basta con ese aviso y con los NOTICE.
    choices = re.split(r"\s+OR\s+|/", package.get("license") or "")
    if "MIT" in choices:
        mit = {n: t for n, t in texts.items() if "mit" in n.lower()}
        if mit:
            return mit | {n: t for n, t in texts.items() if n.lower().startswith(("notice", "copyright"))}
    return texts


def key(text):
    return re.sub(r"\s+", " ", text).strip().lower()


def main():
    groups, titles, missing = defaultdict(list), {}, []
    for package in shipped():
        name = f"{package['name']} {package['version']}"
        texts = files(package)
        if not texts:
            missing.append((name, package))
        for text in texts.values():
            groups[key(text)].append(name)
            titles.setdefault(key(text), text)

    out = [
        "# Avisos de terceros",
        "",
        "Generado con `python scripts/avisos.py`. Reúne las licencias de las dependencias que se enlazan en los "
        "ejecutables de Windows x64, según [Cargo.lock](Cargo.lock). Los paquetes con el mismo texto comparten "
        "sección. Cuando un paquete permite elegir, se usa su licencia MIT.",
        "",
        "El mapa de teclas y parte del protocolo proceden de K673 Control, © 2026 A7ALABS. Su aviso MIT está en "
        "[LICENSE](LICENSE).",
        "",
    ]
    if missing:
        out += [
            "## Paquetes sin archivo de licencia propio",
            "",
            "Declaran su licencia en los metadatos. Los textos de MIT y Apache 2.0 aparecen más abajo.",
            "",
        ]
        for name, package in missing:
            authors = ", ".join(re.sub(r"\s*<[^>]*>", "", a) for a in package["authors"]) or "sin autores declarados"
            link = package.get("repository") or package.get("homepage") or ""
            out.append(f"- {name}: {package.get('license')}. {authors}. {link}".rstrip())
        out.append("")
    for text_key, names in sorted(groups.items(), key=lambda g: g[1][0]):
        fence = "````" if "```" in titles[text_key] else "```"
        out += ["## " + ", ".join(dict.fromkeys(names)), "", fence + "text", titles[text_key], fence, ""]
    Path("THIRD_PARTY_NOTICES.md").write_text("\n".join(out), "utf-8", newline="\n")
    print(len(groups), "textos;", len(missing), "paquetes sin archivo:")
    for name, package in missing:
        print("  ", name, "|", package.get("license"))


main()
