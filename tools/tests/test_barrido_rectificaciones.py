import contextlib
import importlib.util
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location(
    "barrido_rectificaciones", Path(__file__).resolve().parents[1] / "barrido_rectificaciones.py"
)
mod = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = mod  # las dataclasses buscan su módulo por nombre
spec.loader.exec_module(mod)

# Nota inventada: primero se escribió que la rampa medía 4.50 y luego se supo que mide 3.20.
NOTE = """# Registro de la nave de ejemplo

## Lunes: lectura de la planta

La rampa de acceso mide **4.50 m** de ancho, en dos tramos.

La escalera sube 4.50 m hasta la cubierta.

- Ancho de la rampa: 4,50
- Pendiente: 8 %

| Elemento | Ancho |
|---|---|
| Rampa | 4.500 |
| Puerta | 0.90 |

Decisiones: se modela la rampa con 4.5 de ancho.

> **ESTO ESTABA MAL: la rampa mide 3.20.** Ver la entrada del martes.

## Martes: RECTIFICO el ancho de la rampa

Escribí que la rampa medía 4.50 y es falso: mide 3.20, medido en la planta.

## Miércoles: pendientes

La rampa quedó en 3.20. Resumen del 14.50 de fachada y del 4.505 del eje.

```
ancho_rampa = 4.50
```
"""


def sweep(text, **options):
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "registro.md"
        path.write_text(text, encoding="utf-8")
        marks = mod.mark_patterns(tuple(options.pop("marks", ())))
        return mod.sweep([path], mod.matcher(**options), marks=marks)


class Numbers(unittest.TestCase):
    def test_same_value_in_other_spellings(self):
        import re

        pattern = re.compile(mod.number_pattern("4.50"))
        for text in ("4.50", "4,50", "4.5", "4.500", "mide 4.50 m", "(4,5)", "4.50."):
            self.assertTrue(pattern.search(text), text)
        for text in ("14.50", "4.505", "4.05", "4", "4.50.1", "24,50", "0.4.50"):
            self.assertFalse(pattern.search(text), text)
        whole = re.compile(mod.number_pattern("6"))
        self.assertTrue(whole.search("hueco de 6.00") and whole.search("6,0"))
        self.assertFalse(whole.search("6 hojas") or whole.search("6.10"))

    def test_rejects_what_is_not_a_number(self):
        for bad in ("", "4.5.0", "abc", "-4.5"):
            with self.assertRaises(ValueError):
                mod.number_pattern(bad)


class Units(unittest.TestCase):
    def test_reading_units_and_headings(self):
        units = mod.split_units(NOTE)
        kinds = [unit.kind for unit in units]
        self.assertEqual(kinds.count("item"), 2)
        self.assertEqual(kinds.count("row"), 4)
        self.assertEqual(kinds.count("quote"), 1)
        self.assertEqual(kinds.count("code"), 1)
        first = units[0]
        self.assertEqual((first.line, first.headings),
                         (5, ("Registro de la nave de ejemplo", "Lunes: lectura de la planta")))
        self.assertEqual(units[-1].headings[-1], "Miércoles: pendientes")

    def test_list_item_keeps_its_indented_continuation(self):
        units = mod.split_units("- uno\n  sigue\n- dos\n\ntexto\nmás texto\n")
        self.assertEqual([(u.kind, u.text) for u in units],
                         [("item", "- uno\n  sigue"), ("item", "- dos"),
                          ("text", "texto\nmás texto")])


class Sweep(unittest.TestCase):
    def states(self, result):
        return [(hit["line"], hit["state"]) for hit in result["hits"]]

    def test_live_marked_and_correction_are_told_apart(self):
        result = sweep(NOTE, number="4.50")
        self.assertEqual(self.states(result), [
            (5, "viva"),            # párrafo afirmativo sin marca
            (7, "viva"),            # otro 4.50: se lista, lo decide quien lee
            (9, "viva"),            # renglón de lista
            (14, "viva"),           # fila de tabla
            (17, "marcada"),        # lleva la cita con la marca justo debajo
            (23, "en_correccion"),  # bajo un encabezado «RECTIFICO»
            (30, "viva"),           # bloque de código
        ])
        self.assertEqual(result["counts"], {"viva": 5, "marcada": 1, "en_correccion": 1})

    def test_context_narrows_to_the_subject(self):
        result = sweep(NOTE, number="4.50", context="rampa")
        self.assertEqual([line for line, _ in self.states(result)], [5, 9, 14, 17, 23, 30])

    def test_a_mark_further_down_does_not_cover_the_sentence(self):
        text = "La rampa mide 4.50.\n\nOtra cosa.\n\n> ESTABA MAL: mide 3.20.\n"
        self.assertEqual(self.states(sweep(text, number="4.50")), [(1, "viva")])

    def test_the_mark_itself_and_struck_text_count_as_correction(self):
        text = ("> ESTO ESTABA MAL: dije 4.50 y son 3.20.\n\n"
                "La rampa mide ~~4.50~~ 3.20.\n\n> Corrección: no eran 4.50.\n\n"
                "Dije 4.50 y era falso.\n")
        self.assertEqual([state for _, state in self.states(sweep(text, number="4.50"))],
                         ["en_correccion"] * 4)

    def test_ordinary_words_in_a_paragraph_do_not_hide_a_live_statement(self):
        # Caso real: «el perfil está mal» hablaba de otra cosa y tapaba la frase falsa.
        for text in ("El perfil está mal. La rampa mide 4.50, y eso manda.\n",
                     "Tras la corrección del eje, la rampa mide 4.50.\n",
                     "Ya no hay duda: la rampa mide 4.50.\n",
                     "No es cierto que falte la baranda. La rampa mide 4.50.\n"):
            self.assertEqual(self.states(sweep(text, number="4.50")), [(1, "viva")], text)

    def test_headings_accept_the_wider_marks(self):
        for heading in ("CORRECCION a la entrada del lunes", "Corregir sin tocar la vieja",
                        "Rectifico"):
            text = f"## {heading}\n\nLa rampa no mide 4.50.\n"
            self.assertEqual(self.states(sweep(text, number="4.50")), [(3, "en_correccion")])

    def test_marks_are_strict_but_can_be_extended(self):
        text = "La rampa mide 4.50.\n\n> OJO: dato superado el martes.\n"
        self.assertEqual(self.states(sweep(text, number="4.50")), [(1, "viva")])
        self.assertEqual(self.states(sweep(text, number="4.50", marks=[r"dato superado"])),
                         [(1, "marcada")])
        own = "> YA NO: la rampa no mide 4.50.\n"
        self.assertEqual(self.states(sweep(own, number="4.50")), [(1, "en_correccion")])

    def test_phrase_ignores_case_accents_and_line_breaks(self):
        text = "Entre los dos MANDA el\nmodelo de táller.\n\nManda el plano.\n"
        result = sweep(text, phrase="manda el modelo de taller")
        self.assertEqual(self.states(result), [(1, "viva")])
        self.assertEqual(self.states(sweep(text, regex=r"manda\s+el\s+\w+")),
                         [(1, "viva"), (4, "viva")])

    def test_exactly_one_kind_of_datum(self):
        for options in ({}, {"number": "1.0", "phrase": "x"}, {"phrase": "  "}):
            with self.assertRaises(ValueError):
                mod.matcher(**options)


class Files(unittest.TestCase):
    def test_walks_folders_by_extension_and_skips_tool_folders(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name in ("a.md", "sub/b.txt", "c.csv", ".git/d.md", ".obsidian/e.md"):
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("La rampa mide 4.50.\n", encoding="utf-8")
            marks = mod.mark_patterns()
            found = mod.matcher(number="4.50")
            result = mod.sweep([root], found, marks=marks)
            self.assertEqual(sorted(Path(hit["file"]).name for hit in result["hits"]),
                             ["a.md", "b.txt"])
            self.assertEqual(result["files"], 2)
            direct = mod.sweep([root / "c.csv"], found, marks=marks)
            self.assertEqual(direct["counts"]["viva"], 1)  # un archivo nombrado se lee siempre
            with self.assertRaisesRegex(ValueError, "No existe"):
                mod.sweep([root / "falta"], found, marks=marks)


class CommandLine(unittest.TestCase):
    def run_main(self, *argv):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = mod.main(list(argv))
        return code, out.getvalue(), err.getvalue()

    def test_exit_code_follows_live_hits(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "registro.md"
            path.write_text(NOTE, encoding="utf-8")
            code, out, _ = self.run_main(str(path), "--numero", "4.50", "--contexto", "rampa")
            self.assertEqual(code, 1)
            lines = out.splitlines()
            self.assertEqual(lines[0], "archivos=1  vivas=4  marcadas=1  en_correccion=1")
            self.assertTrue(lines[1].startswith("VIVA"))
            self.assertTrue(lines[-1].startswith("EN_CORRECCION"))
            code, out, _ = self.run_main(str(path), "--frase", "medía 4.50", "--json")
            self.assertEqual(code, 0)
            self.assertEqual(json.loads(out)["counts"],
                             {"viva": 0, "marcada": 0, "en_correccion": 1})

    def test_usage_errors_exit_2(self):
        code, _, err = self.run_main("x.md")
        self.assertEqual(code, 2)
        self.assertIn("exactamente uno", json.loads(err)["error"])
        code, _, err = self.run_main("x.md", "--regex", "(")
        self.assertEqual(code, 2)


if __name__ == "__main__":
    unittest.main()
