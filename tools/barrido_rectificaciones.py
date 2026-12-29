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
a otra cosa que mide lo mismo. Sale con 1 si queda alguna viva o si algún
archivo no se pudo leer, y con 2 si no había nada que barrer.

Ante la duda, viva: mirar de más cuesta un vistazo y dar por corregido lo
que no lo está esconde el error. Por eso las palabras de un párrafo corriente
nunca lo dan por corregido: «el perfil está mal» o «hay tres falsos techos»
hablan de otra cosa. Una aparición solo deja de estar viva si:

- el propio dato está tachado (``~~4.50~~``);
- está dentro de una cita (``>``) que lleva una marca de corrección;
- cuelga, hasta dos niveles, de un encabezado que es una corrección
  («Corrección…», «Lunes — RECTIFICO: …») y no un pendiente («por corregir»);
- o la unidad siguiente, en la misma sección, es una cita con marca.

Cada aparición que no sale viva dice por qué. La regla del encabezado es la
más débil —«Corrección de los ejes» corrige un modelo, no una nota—, así que
esas conviene repasarlas también.

Solo biblioteca estándar.
"""

from __future__ import annotations

import argparse
import codecs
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
# Marcas que valen dentro de una cita: ahí se escriben a propósito.
QUOTE_MARKS = (
    r"\bestaba mal\b", r"\besta mal\b", r"\b(?:es|era) falso\b", r"\bse corrige\b",
    r"\bcorrecci", r"\bcorregid", r"\bcorrijo\b", r"\brectific", r"\bmal planteado\b",
    r"\bno modelar\b", r"\bsin efecto\b", r"\bno es cierto\b", r"\berror (?:propio|mio)\b",
    r"\bya no\b",
)
# En un encabezado solo valen las formas que afirman una corrección hecha, y solo si lo
# abren o siguen a un separador («Lunes — RECTIFICO: …»). «Ejes corregidos a la cadena» o
# «barrido de rectificaciones» hablan de otra cosa.
HEADING_MARKS = (
    r"correccion(?:es)?\b", r"corregid[oa]s?\b", r"corrijo\b",
    r"rectific(?:o|a|acion|aciones|ado|ada)\b", r"fe de erratas\b",
)
HEADING_ANCHOR = r"(?:^|[—–:·)\-]\s*)"
PENDING = re.compile(r"\bpendientes?\b|\b(?:por|sin|a) (?:corregir|rectificar)\b")
HEADING_LEVELS = 2  # el encabezado más cercano y su padre; uno más lejano cubre demasiado
_LIST = re.compile(r"\s*(?:[-*+]|\d+[.)])\s+")
_HEADING = re.compile(r"(#{1,6})\s+(.*)")
_STRUCK = re.compile(r"~~.+?~~", re.DOTALL)
_QUOTE_PREFIX = re.compile(r"^[ \t]*(?:>[ \t]?)+", re.MULTILINE)
_EMPHASIS = re.compile(r"\*+|`+|__+")


@dataclass
class Unit:
    """Un trozo que se lee suelto: párrafo, renglón de lista, fila, cita o encabezado."""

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


def readable(text: str) -> str:
    """El texto como se lee: sin los «>» de cita ni los signos de énfasis."""
    return _EMPHASIS.sub("", _QUOTE_PREFIX.sub("", text))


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
            units.append(Unit(number, heading.group(2).strip(), "heading",
                              tuple(headings[k] for k in sorted(headings))))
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
    """Marcas de corrección: las de cita y las de encabezado."""

    quote: re.Pattern
    heading: re.Pattern


def mark_patterns(extra: tuple[str, ...] = ()) -> Marks:
    """Marcas por defecto; las añadidas valen en citas y en encabezados."""
    more = tuple(unaccent(mark) for mark in extra)
    return Marks(re.compile("|".join(QUOTE_MARKS + more), re.IGNORECASE),
                 re.compile(HEADING_ANCHOR + "(?:" + "|".join(HEADING_MARKS + more) + ")",
                            re.IGNORECASE))


def is_correction_heading(heading: str, marks: Marks) -> bool:
    """Un encabezado que afirma una corrección, no uno que la deja pendiente."""
    plain = fold(heading)
    return bool(marks.heading.search(plain)) and not PENDING.search(plain)


def classify(units: list[Unit], index: int, marks: Marks,
             found: Callable[[str], bool]) -> tuple[str, str]:
    """Estado de la unidad y por qué: corrección, marca pegada o viva."""
    unit = units[index]
    if not found(_STRUCK.sub(" ", unit.text)):
        return "en_correccion", "el dato está tachado"
    if unit.kind == "quote" and marks.quote.search(fold(readable(unit.text))):
        return "en_correccion", "cita con marca"
    for heading in reversed(unit.headings[-HEADING_LEVELS:]):
        if is_correction_heading(heading, marks):
            return "en_correccion", f"encabezado «{heading}»"
    following = units[index + 1] if index + 1 < len(units) else None
    if (following and following.kind == "quote" and following.headings == unit.headings
            and marks.quote.search(fold(readable(following.text)))):
        return "marcada", f"cita con marca en la línea {following.line}"
    return "viva", ""


def read_text(path: Path) -> tuple[str | None, str | None]:
    """Texto del archivo y, si lo hubo, el aviso de cómo se leyó.

    Un archivo que no se pudo decodificar devuelve ``None``: decir «cero
    apariciones» de algo que no se leyó sería mentir.
    """
    data = path.read_bytes()
    try:
        if data.startswith((codecs.BOM_UTF16_LE, codecs.BOM_UTF16_BE)):
            return data.decode("utf-16"), None
        if b"\x00" in data[:4096]:
            return None, "parece UTF-16 sin marca de orden o un binario: no se leyó."
        return data.decode("utf-8-sig"), None
    except UnicodeDecodeError:
        return data.decode("cp1252", errors="replace"), "no es UTF-8: se leyó como cp1252."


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
    hits, warnings, unread = [], [], []
    files = files_under(roots, extensions)
    for path in files:
        text, warning = (None, "más de 5 MB: no se leyó.") if (
            path.stat().st_size > MAX_BYTES) else read_text(path)
        if warning:
            warnings.append(f"{path}: {warning}")
        if text is None:
            unread.append(str(path))
            continue
        units = split_units(text)
        for index, unit in enumerate(units):
            if found(unit.text):
                state, reason = classify(units, index, marks, found)
                hits.append({"file": str(path), "line": unit.line, "state": state,
                             "reason": reason,
                             "heading": unit.headings[-1] if unit.headings else "",
                             "text": " ".join(unit.text.split())})
    counts = {state: sum(hit["state"] == state for hit in hits)
              for state in ("viva", "marcada", "en_correccion")}
    return {"files": len(files), "unread": unread, "counts": counts, "hits": hits,
            "warnings": warnings}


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
        plain = fold(readable(text))
        return bool(datum.search(plain)) and (near is None or bool(near.search(plain)))

    return found


def _report(result: dict, limit: int) -> str:
    counts = result["counts"]
    lines = [f"archivos={result['files']}  vivas={counts['viva']}  "
             f"marcadas={counts['marcada']}  en_correccion={counts['en_correccion']}"
             + (f"  SIN_LEER={len(result['unread'])}" if result["unread"] else "")]
    for hit in sorted(result["hits"], key=lambda hit: (hit["state"] != "viva", hit["file"],
                                                       hit["line"])):
        text = hit["text"] if len(hit["text"]) <= limit else hit["text"][:limit] + "…"
        why = f"  ({hit['reason']})" if hit["reason"] else ""
        lines.append(f"{hit['state'].upper():14}{hit['file']}:{hit['line']}{why}  "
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
        extensions = tuple("." + ext.lower().lstrip(".") for ext in args.ext)
        result = sweep(args.rutas, found, marks=mark_patterns(tuple(args.marca)),
                       extensions=extensions)
        if result["files"] == 0:
            raise ValueError("No hay ningún archivo que barrer con esas rutas y extensiones.")
    except (ValueError, re.error, OSError) as exc:
        print(json.dumps({"ok": False, "error": str(exc)}, ensure_ascii=False), file=sys.stderr)
        return 2
    print(json.dumps(result, ensure_ascii=False, indent=2) if args.json
          else _report(result, args.largo))
    return 1 if result["counts"]["viva"] or result["unread"] else 0


if __name__ == "__main__":
    sys.exit(main())
