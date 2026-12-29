"""Barrido de rectificaciones: dónde sigue vivo un dato que ya se sabe falso.

Corregir un dato escribiendo la versión buena en otro sitio no lo corrige:
lo duplica. La frase falsa sigue en su párrafo, y quien lea solo ese párrafo
la toma por cierta. Después de rectificar hay que buscar el dato en todos
los archivos y comprobar que cada aparición lleva su marca al lado.

Este guion hace esa búsqueda. Parte cada archivo en las unidades que alguien
lee sueltas —párrafo, renglón de lista, fila de tabla, cita— y clasifica
cada aparición del dato:

- ``viva``: sin marca. Hay que mirarla: o se marca, o sigue siendo cierta.
- ``marcada``: la unidad que la sigue es una cita con una marca de corrección.
- ``en_correccion``: la propia unidad, o su encabezado, es una corrección.

No edita nada y no decide qué es cierto: una aparición viva puede referirse
a otra cosa que mide lo mismo. Sale con 1 si queda alguna viva.

Ante la duda, viva: mirar de más cuesta un vistazo y dar por corregido lo
que no lo está esconde el error. Por eso un párrafo corriente solo cuenta
como corrección con unas pocas marcas inequívocas («estaba mal», «era
falso», texto tachado); las marcas más abiertas («corrección», «está mal»,
«ya no») valen solo en una cita o en un encabezado, que es donde se escriben
a propósito. «El perfil está mal» dentro de un párrafo no es una marca.

    python tools/barrido_rectificaciones.py --numero 4.50 --contexto "rampa|ancho" notas/
    python tools/barrido_rectificaciones.py --frase "manda el taller" notas/ registro.md

Solo biblioteca estándar.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import unicodedata
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path

EXTENSIONS = (".md", ".txt")
SKIPPED = {".git", ".obsidian", ".venv", "node_modules", "__pycache__"}
MAX_BYTES = 5 * 1024 * 1024
# Valen en cualquier unidad: casi no aparecen fuera de una rectificación.
STRONG_MARKS = (r"estaba mal", r"era falso", r"es falso", r"se corrige", r"rectific", r"~~")
# Valen solo en una cita o en un encabezado: en un párrafo corriente son frases normales.
DELIBERATE_MARKS = STRONG_MARKS + (
    r"esta mal", r"correcc", r"correg", r"corrig", r"mal planteado", r"no modelar",
    r"sin efecto", r"no es cierto", r"error (propio|mio)", r"ya no",
)
_LIST = re.compile(r"\s*(?:[-*+]|\d+[.)])\s+")
_HEADING = re.compile(r"(#{1,6})\s+(.*)")


@dataclass
class Unit:
    """Un trozo que se lee suelto: párrafo, renglón de lista, fila de tabla o cita."""

    line: int
    text: str
    kind: str
    headings: tuple[str, ...]


def unaccent(text: str) -> str:
    """Quita los acentos sin tocar lo demás (vale también para una regex)."""
    plain = unicodedata.normalize("NFD", text)
    return "".join(char for char in plain if unicodedata.category(char) != "Mn")


def fold(text: str) -> str:
    """Minúsculas y sin acentos, para comparar marcas y frases."""
    return unaccent(text).lower()


def number_pattern(number: str) -> str:
    """Regex del mismo valor con punto o coma y con más o menos ceros finales.

    «4.50» encuentra 4.5, 4,50 y 4.500; no encuentra 14.50, 4.505 ni un 4
    suelto, que daría demasiados falsos positivos.
    """
    match = re.fullmatch(r"(\d+)(?:[.,](\d+))?", number.strip())
    if not match:
        raise ValueError(f"--numero espera algo como 4.50 y recibió {number!r}.")
    whole, decimals = match.group(1), (match.group(2) or "").rstrip("0")
    tail = f"{decimals}0*" if decimals else "0+"
    return rf"(?<![\d.,]){whole}[.,]{tail}(?![\d])(?![.,]\d)"


def _kind(line: str) -> str:
    stripped = line.lstrip()
    if stripped.startswith(">"):
        return "quote"
    if stripped.startswith("|"):
        return "row"
    return "item" if _LIST.match(line) else "text"


def split_units(text: str) -> list[Unit]:
    """Parte un texto Markdown en unidades de lectura, con sus encabezados."""
    units: list[Unit] = []
    headings: dict[int, str] = {}
    current: Unit | None = None
    fenced = False
    for number, line in enumerate(text.splitlines(), start=1):
        if line.lstrip().startswith("```"):
            fenced = not fenced
            current = None
            continue
        heading = None if fenced else _HEADING.match(line)
        if heading:
            level = len(heading.group(1))
            headings = {k: v for k, v in headings.items() if k < level}
            headings[level] = heading.group(2).strip()
            current = None
            continue
        if not line.strip():
            current = None
            continue
        kind = "code" if fenced else _kind(line)
        continues = current is not None and (
            (kind == current.kind and kind in ("quote", "text", "code"))
            or (kind == "text" and current.kind == "item" and line.startswith((" ", "\t"))))
        if continues:
            current.text += "\n" + line
        else:
            current = Unit(number, line, kind, tuple(headings[k] for k in sorted(headings)))
            units.append(current)
    return units


@dataclass(frozen=True)
class Marks:
    """Marcas de corrección: las inequívocas y las que piden cita o encabezado."""

    strong: re.Pattern
    deliberate: re.Pattern


def mark_patterns(extra: tuple[str, ...] = ()) -> Marks:
    """Marcas por defecto; las añadidas valen en citas y encabezados."""
    more = tuple(unaccent(mark) for mark in extra)
    return Marks(re.compile("|".join(STRONG_MARKS), re.IGNORECASE),
                 re.compile("|".join(DELIBERATE_MARKS + more), re.IGNORECASE))


def classify(units: list[Unit], index: int, marks: Marks) -> str:
    """Decide si la unidad es una corrección, lleva la marca pegada o sigue viva."""
    unit = units[index]
    own = marks.deliberate if unit.kind == "quote" else marks.strong
    if own.search(fold(unit.text)) or any(marks.deliberate.search(fold(heading))
                                          for heading in unit.headings):
        return "en_correccion"
    following = units[index + 1] if index + 1 < len(units) else None
    if (following and following.kind == "quote"
            and marks.deliberate.search(fold(following.text))):
        return "marcada"
    return "viva"


def files_under(roots: list[Path], extensions: tuple[str, ...]) -> list[Path]:
    found: list[Path] = []
    for root in roots:
        if root.is_file():
            found.append(root)
        elif root.is_dir():
            found += [path for path in sorted(root.rglob("*"))
                      if path.is_file() and path.suffix.lower() in extensions
                      and not SKIPPED.intersection(path.relative_to(root).parts)]
        else:
            raise ValueError(f"No existe: {root}")
    return found


def sweep(roots: list[Path], found: Callable[[str], bool], *, marks: Marks,
          extensions: tuple[str, ...] = EXTENSIONS) -> dict:
    """Clasifica cada unidad de lectura en la que ``found`` reconoce el dato."""
    hits, warnings = [], []
    files = files_under(roots, extensions)
    for path in files:
        if path.stat().st_size > MAX_BYTES:
            warnings.append(f"{path}: más de 5 MB, no se leyó.")
            continue
        try:
            units = split_units(path.read_text(encoding="utf-8", errors="replace"))
        except OSError as exc:
            warnings.append(f"{path}: no se pudo leer ({exc}).")
            continue
        for index, unit in enumerate(units):
            if found(unit.text):
                hits.append({"file": str(path), "line": unit.line,
                             "state": classify(units, index, marks),
                             "heading": unit.headings[-1] if unit.headings else "",
                             "text": " ".join(unit.text.split())})
    counts = {state: sum(hit["state"] == state for hit in hits)
              for state in ("viva", "marcada", "en_correccion")}
    return {"files": len(files), "counts": counts, "hits": hits, "warnings": warnings}


def matcher(*, number: str | None = None, phrase: str | None = None,
            regex: str | None = None, context: str | None = None) -> Callable[[str], bool]:
    """Función que dice si una unidad contiene el dato (y el contexto, si se pide).

    El número se busca tal cual; la frase, la regex y el contexto se comparan
    sin acentos y sin distinguir mayúsculas.
    """
    if sum(value is not None for value in (number, phrase, regex)) != 1:
        raise ValueError("Indique exactamente uno: --numero, --frase o --regex.")
    if number is not None:
        datum = re.compile(number_pattern(number))
    elif phrase is not None:
        if not phrase.split():
            raise ValueError("--frase no puede estar vacía.")
        datum = re.compile(r"\s+".join(re.escape(word) for word in fold(phrase).split()))
    else:
        datum = re.compile(unaccent(regex), re.IGNORECASE)
    near = re.compile(unaccent(context), re.IGNORECASE) if context else None

    def found(text: str) -> bool:
        plain = fold(text)
        return bool(datum.search(text if number is not None else plain)) and (
            near is None or bool(near.search(plain)))

    return found


def _report(result: dict, limit: int) -> str:
    counts = result["counts"]
    lines = [f"archivos={result['files']}  vivas={counts['viva']}  "
             f"marcadas={counts['marcada']}  en_correccion={counts['en_correccion']}"]
    for hit in sorted(result["hits"], key=lambda hit: (hit["state"] != "viva", hit["file"],
                                                       hit["line"])):
        text = hit["text"] if len(hit["text"]) <= limit else hit["text"][:limit] + "…"
        lines.append(f"{hit['state'].upper():14}{hit['file']}:{hit['line']}  "
                     f"[{hit['heading']}]  {text}")
    lines += [f"AVISO  {warning}" for warning in result["warnings"]]
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    cli = argparse.ArgumentParser(
        description="Busca dónde sigue vivo un dato ya rectificado. No edita nada.")
    cli.add_argument("rutas", nargs="+", type=Path, help="Archivos o carpetas")
    cli.add_argument("--numero", help="Valor numérico; admite punto o coma y ceros finales")
    cli.add_argument("--frase", help="Frase literal, sin distinguir mayúsculas")
    cli.add_argument("--regex", help="Expresión regular propia")
    cli.add_argument("--contexto", help="Regex que la unidad debe contener, sin acentos")
    cli.add_argument("--marca", action="append", default=[],
                     help="Marca adicional (regex), válida en citas y encabezados")
    cli.add_argument("--ext", nargs="+", default=list(EXTENSIONS))
    cli.add_argument("--largo", type=int, default=220, help="Caracteres de texto por aparición")
    cli.add_argument("--json", action="store_true")
    args = cli.parse_args(argv)
    try:
        found = matcher(number=args.numero, phrase=args.frase, regex=args.regex,
                        context=args.contexto)
        result = sweep(args.rutas, found, marks=mark_patterns(tuple(args.marca)),
                       extensions=tuple(ext.lower() for ext in args.ext))
    except (ValueError, re.error) as exc:
        print(json.dumps({"ok": False, "error": str(exc)}, ensure_ascii=False), file=sys.stderr)
        return 2
    print(json.dumps(result, ensure_ascii=False, indent=2) if args.json
          else _report(result, args.largo))
    return 1 if result["counts"]["viva"] else 0


if __name__ == "__main__":
    sys.exit(main())
