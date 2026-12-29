import contextlib
import importlib.util
import io
import json
import os
import socket
import sys
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

spec = importlib.util.spec_from_file_location(
    "sonda_puente", Path(__file__).resolve().parents[1] / "sonda_puente.py"
)
mod = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = mod  # las dataclasses buscan su módulo por nombre
spec.loader.exec_module(mod)

OPEN = {"pid": 4242, "title": "Programa 2027 - [Nave de ejemplo - Vista 3D: {3D}]",
        "exe": r"C:\Programas\Programa 2027\Programa.exe", "started": "2026-01-01T08:00:00"}
HOME = {"pid": 5151, "title": "Programa 2025 - [Inicio]",
        "exe": r"C:\Programas\Programa 2025\Programa.exe", "started": "2026-01-01T09:00:00"}
PATTERN = r"\[(?P<doc>.+?) - [^\[\]]+\]\s*$"
VERSION = r"Programa (?P<version>\d{4})"


class Bridge(BaseHTTPRequestHandler):
    """Puente de mentira: /ligera contesta; /api se queda en la cola si está bloqueada."""

    blocked = threading.Event()
    release = threading.Event()

    def do_GET(self):
        if self.path == "/api" and self.blocked.is_set():
            self.release.wait(5)
        code = 200 if self.path in ("/ligera", "/api") else 500
        with contextlib.suppress(ConnectionError):  # la sonda ya colgó: es lo que se prueba
            if self.path == "/redirige":
                self.send_response(302)
                self.send_header("Location", f"http://{mod.HOST}:{self.server.server_port}/ligera")
                self.end_headers()
                return
            if self.path == "/basura":
                self.wfile.write(b"esto no es HTTP\r\n\r\n")
                return
            self.send_response(code)
            self.end_headers()
            self.wfile.write(b"{}")

    def log_message(self, *_):
        pass


def free_port() -> int:
    with socket.socket() as probe:
        probe.bind((mod.HOST, 0))
        return probe.getsockname()[1]


class WithBridge(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.server = ThreadingHTTPServer((mod.HOST, 0), Bridge)
        cls.port = cls.server.server_address[1]
        threading.Thread(target=cls.server.serve_forever, daemon=True).start()

    @classmethod
    def tearDownClass(cls):
        Bridge.release.set()
        cls.server.shutdown()
        cls.server.server_close()

    def setUp(self):
        Bridge.blocked.clear()
        Bridge.release.clear()

    def profile(self, port=None):
        return mod.Profile("Programa", PATTERN, VERSION, port or self.port, "/ligera", "/api")

    def run_probe(self, processes, **options):
        options.setdefault("timeouts", (2.0, 0.5))
        return mod.probe(options.pop("profile", self.profile()),
                         lister=lambda name: list(processes), **options)

    def test_process_states_never_contact_the_bridge(self):
        def forbidden(*_):
            raise AssertionError("no debía contactar con el puente")

        quiet = {"port_check": forbidden, "opener": forbidden}
        self.assertEqual(self.run_probe([], **quiet)["state"], "sin_proceso")
        self.assertEqual(self.run_probe([HOME], bridge=True, api=True, **quiet)["state"],
                         "sin_documento")
        self.assertEqual(self.run_probe([dict(OPEN, title="")], bridge=True, **quiet)["state"],
                         "sin_documento")
        result = self.run_probe([OPEN], **quiet)
        self.assertEqual((result["state"], result["ok"]), ("documento_abierto", True))
        self.assertEqual(result["chosen"]["document"], "Nave de ejemplo")
        self.assertEqual(result["chosen"]["version"], "2027")
        self.assertIsNone(result["bridge"])

    def test_expected_pid_and_version_catch_the_wrong_process(self):
        both = [HOME, OPEN]
        result = self.run_probe(both)
        self.assertEqual(result["chosen"]["pid"], 4242)  # el que tiene documento
        self.assertEqual(len(result["warnings"]), 1)
        self.assertEqual(self.run_probe(both, expected_pid=5151)["state"], "sin_documento")
        self.assertEqual(self.run_probe(both, expected_pid=7)["state"], "proceso_distinto")
        self.assertEqual(self.run_probe([OPEN], expected_version="2025")["state"],
                         "proceso_distinto")
        self.assertEqual(self.run_probe([OPEN], expected_version="2027")["state"],
                         "documento_abierto")

    def test_healthy_bridge_and_blocked_queue(self):
        alive = self.run_probe([OPEN], bridge=True)
        self.assertEqual((alive["state"], alive["ok"]), ("puente_vivo", True))
        self.assertNotIn("api", alive["bridge"])
        healthy = self.run_probe([OPEN], api=True)
        self.assertEqual((healthy["state"], healthy["ok"]), ("sano", True))
        Bridge.blocked.set()
        stuck = self.run_probe([OPEN], api=True)
        self.assertEqual((stuck["state"], stuck["ok"]), ("cola_bloqueada", False))
        self.assertTrue(stuck["bridge"]["light"]["ok"])
        self.assertEqual(stuck["bridge"]["api"]["error"], "expira")
        self.assertIn("Reintentar no sirve", stuck["advice"])

    def test_closed_port_and_dead_light_route(self):
        closed = self.run_probe([OPEN], bridge=True, profile=self.profile(free_port()))
        self.assertEqual(closed["state"], "puente_no_escucha")
        self.assertEqual(closed["bridge"], {"port": closed["bridge"]["port"], "listening": False})
        broken = mod.Profile("Programa", PATTERN, VERSION, self.port, "/no-existe", "/api")
        dead = self.run_probe([OPEN], bridge=True, profile=broken)
        self.assertEqual(dead["state"], "puente_sin_respuesta")
        self.assertEqual(dead["bridge"]["light"]["status"], 500)

    def test_redirects_and_garbage_are_failures_not_exceptions(self):
        moved = mod.fetch(self.port, "/redirige", 2.0)
        self.assertEqual((moved["ok"], moved["status"]), (False, 302))
        garbage = mod.fetch(self.port, "/basura", 2.0)
        self.assertFalse(garbage["ok"])
        self.assertIn("no es HTTP", garbage["error"])
        for route in ("ligera", "/con espacio", "//otro.host/x\n"):
            with self.assertRaises(ValueError):
                mod.fetch(self.port, route, 1.0)
        for port in (0, 70000, -1):
            with self.assertRaisesRegex(ValueError, "fuera de rango"):
                mod.fetch(port, "/ligera", 1.0)

    def test_environment_proxy_is_ignored(self):
        previous = os.environ.get("HTTP_PROXY")
        os.environ["HTTP_PROXY"] = f"http://{mod.HOST}:{free_port()}"  # nadie escucha ahí
        try:
            self.assertTrue(mod.fetch(self.port, "/ligera", 2.0)["ok"])
        finally:
            if previous is None:
                del os.environ["HTTP_PROXY"]
            else:
                os.environ["HTTP_PROXY"] = previous

    def test_profile_without_bridge_cannot_be_probed_over_http(self):
        with self.assertRaisesRegex(ValueError, "no declara puerto"):
            self.run_probe([OPEN], bridge=True, profile=mod.Profile("Programa", PATTERN))
        with self.assertRaisesRegex(ValueError, "empezar por"):
            mod.fetch(self.port, "ligera", 1.0)

    def test_expected_version_picks_among_several_open_documents(self):
        older = dict(OPEN, pid=1, title="Programa 2025 - [Otra nave - Planta]",
                     exe=r"C:\Programas\Programa 2025\Programa.exe")
        result = self.run_probe([older, OPEN], expected_version="2027")
        self.assertEqual((result["state"], result["chosen"]["pid"]), ("documento_abierto", 4242))
        self.assertEqual(self.run_probe([older, OPEN], expected_version="2024")["state"],
                         "proceso_distinto")


class Waiting(unittest.TestCase):
    def test_waits_only_while_the_bridge_is_starting(self):
        states = iter(["puente_no_escucha", "puente_no_escucha", "sano"])
        now, naps = [0.0], []

        def sleep(seconds):
            naps.append(seconds)
            now[0] += seconds

        result = mod.wait(lambda: {"state": next(states)}, 60, interval=5,
                          clock=lambda: now[0], sleep=sleep)
        self.assertEqual((result["state"], result["waited_seconds"], naps), ("sano", 10.0, [5, 5]))

    def test_does_not_wait_when_waiting_cannot_help(self):
        for state in ("sin_proceso", "sin_documento", "cola_bloqueada", "proceso_distinto"):
            naps = []
            result = mod.wait(lambda: {"state": state}, 60, sleep=naps.append)
            self.assertEqual((result["state"], naps), (state, []))

    def test_gives_up_after_the_deadline(self):
        now = [0.0]

        def sleep(seconds):
            now[0] += seconds

        result = mod.wait(lambda: {"state": "puente_no_escucha"}, 12, interval=5,
                          clock=lambda: now[0], sleep=sleep)
        self.assertEqual((result["state"], result["waited_seconds"]), ("puente_no_escucha", 15.0))


class Processes(unittest.TestCase):
    def test_powershell_json_shapes(self):
        self.assertEqual(mod.parse_processes(""), [])
        self.assertEqual(mod.parse_processes(' {"pid": 1} '), [{"pid": 1}])
        self.assertEqual(mod.parse_processes('[{"pid": 1}, {"pid": 2}]'),
                         [{"pid": 1}, {"pid": 2}])

    def test_process_name_cannot_carry_a_command(self):
        for name in ("Revit'; Remove-Item x", "a b", "", "x" * 65):
            with self.assertRaises(ValueError):
                mod.list_processes(name)

    def test_known_profiles(self):
        with_document = {"pid": 1,
                         "title": "Autodesk Revit 2027 - EDICION - [Nave - 3D View: {3D}]",
                         "exe": r"C:\Program Files\Autodesk\Revit 2027\Revit.exe"}
        shown = mod.describe(with_document, mod.PROFILES["revit"])
        self.assertEqual((shown["document"], shown["version"]), ("Nave", "2027"))
        home = mod.describe(dict(with_document, title="Autodesk Revit 2027 - [Home]"),
                            mod.PROFILES["revit"])
        self.assertIsNone(home["document"])
        empty = mod.describe({"pid": 2, "title": "",
                              "exe": r"C:\Tekla\2026.0\bin\TeklaStructures.exe"},
                             mod.PROFILES["tekla"])
        self.assertEqual((empty["document"], empty["version"]), (None, "2026.0"))
        loaded = mod.describe({"pid": 3, "title": "Nave 1500 - modelo de ejemplo",
                               "exe": r"C:\Tekla\2026.0\bin\TeklaStructures.exe"},
                              mod.PROFILES["tekla"])
        self.assertEqual(loaded["version"], "2026.0")  # del ejecutable, no del título

    @unittest.skipUnless(os.name == "nt", "PowerShell de Windows")
    def test_powershell_output_keeps_accents(self):
        text = mod.run_powershell("'{\"title\":\"Cimentación - Añadido\"}'")
        self.assertEqual(mod.parse_processes(text), [{"title": "Cimentación - Añadido"}])

    @unittest.skipUnless(os.name == "nt", "PowerShell de Windows")
    def test_real_process_table(self):
        self.assertEqual(mod.list_processes("proceso-que-no-existe-0000"), [])
        listed = mod.list_processes("powershell")
        self.assertTrue(listed and all(isinstance(p["pid"], int) for p in listed))


class CommandLine(unittest.TestCase):
    def run_main(self, *argv):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = mod.main(list(argv))
        return code, out.getvalue(), err.getvalue()

    def test_usage_errors_exit_2_as_json(self):
        code, _, err = self.run_main()
        self.assertEqual(code, 2)
        self.assertIn("perfil conocido", json.loads(err)["error"])
        code, _, err = self.run_main("--proceso", "x", "--patron-documento", ".+")
        self.assertEqual(code, 2)
        self.assertIn("doc", json.loads(err)["error"])

    @unittest.skipUnless(os.name == "nt", "PowerShell de Windows")
    def test_missing_program_exits_1_with_advice(self):
        code, out, _ = self.run_main("--proceso", "proceso-que-no-existe-0000")
        result = json.loads(out)
        self.assertEqual((code, result["state"]), (1, "sin_proceso"))
        self.assertIn("no está abierto", result["advice"])


if __name__ == "__main__":
    unittest.main()
