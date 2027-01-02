# AutoRebar MCP - ejecutor COM de hilo unico (STA), mismo patron que mcp/etabs y mcp/safe.
#
# FastMCP ejecuta las herramientas sincronas en hilos de trabajo que cambian entre
# llamadas, y un puntero COM obtenido en un hilo no vale en otro. Todo el trabajo
# COM se confina a un solo hilo que se inicializa una vez.

import functools
import logging
import threading
from concurrent.futures import ThreadPoolExecutor

logger = logging.getLogger('autorebar_mcp_server')

_COM_THREAD_ID = None
_EXECUTOR = None
_LOCK = threading.Lock()


def _initializer():
    global _COM_THREAD_ID
    import pythoncom
    pythoncom.CoInitialize()
    _COM_THREAD_ID = threading.get_ident()
    logger.info("Hilo COM inicializado (STA), tid=%s", _COM_THREAD_ID)


def get_executor() -> ThreadPoolExecutor:
    global _EXECUTOR
    with _LOCK:
        if _EXECUTOR is None:
            _EXECUTOR = ThreadPoolExecutor(max_workers=1, thread_name_prefix="autorebar-com",
                                           initializer=_initializer)
            _EXECUTOR.submit(lambda: None).result()
    return _EXECUTOR


def com_call(fn):
    """Decorador: enruta la ejecucion al hilo COM. Si ya se esta en el, ejecuta directo
    (un submit bloqueante desde el propio hilo con max_workers=1 seria un interbloqueo)."""
    @functools.wraps(fn)
    def wrapper(*args, **kwargs):
        ex = get_executor()
        if threading.get_ident() == _COM_THREAD_ID:
            return fn(*args, **kwargs)
        return ex.submit(fn, *args, **kwargs).result()
    return wrapper
