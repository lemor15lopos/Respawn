# Ejecuta una orden sin ahogar el PC: una cada vez, 4 núcleos, prioridad baja y tope de memoria.
import ctypes as C, ctypes.wintypes as W, msvcrt, os, re, subprocess, sys, tempfile, time

HILOS = 4
MASCARA = 0xFF
MEMORIA = 12 << 30

class Basico(C.Structure):
    _fields_ = [("t1", C.c_int64), ("t2", C.c_int64), ("LimitFlags", W.DWORD), ("minimo", C.c_size_t), ("maximo", C.c_size_t),
                ("activos", W.DWORD), ("Affinity", C.c_size_t), ("PriorityClass", W.DWORD), ("planificacion", W.DWORD)]

class Ampliado(C.Structure):
    _fields_ = [("b", Basico), ("io", C.c_uint64 * 6), ("proceso", C.c_size_t), ("JobMemoryLimit", C.c_size_t),
                ("pico1", C.c_size_t), ("pico2", C.c_size_t)]

def limitar():
    k = C.WinDLL("kernel32", use_last_error=True)
    k.CreateJobObjectW.restype = W.HANDLE
    k.CreateJobObjectW.argtypes = [C.c_void_p, W.LPCWSTR]
    k.SetInformationJobObject.argtypes = [W.HANDLE, C.c_int, C.c_void_p, W.DWORD]
    k.GetCurrentProcess.restype = W.HANDLE
    k.AssignProcessToJobObject.argtypes = [W.HANDLE, W.HANDLE]
    j = k.CreateJobObjectW(None, None)
    a = Ampliado()
    # afinidad | prioridad | memoria del conjunto | cerrar todo al acabar
    a.b.LimitFlags = 0x10 | 0x20 | 0x200 | 0x2000
    a.b.Affinity, a.b.PriorityClass, a.JobMemoryLimit = MASCARA, 0x40, MEMORIA
    if not (j and k.SetInformationJobObject(j, 9, C.byref(a), C.sizeof(a)) and k.AssignProcessToJobObject(j, k.GetCurrentProcess())):
        sys.exit(f"suave: no se han podido poner los límites (error {C.get_last_error()}); no compilo")
    return j

def recortar(orden):
    s, i = [], 0
    while i < len(orden):
        x = orden[i]
        if x == "--":
            return s + orden[i:]
        if x in ("-j", "--jobs") and i + 1 < len(orden):
            i += 1
        elif not re.fullmatch(r"-j=?\d+|--jobs=\d+", x):
            s.append(x)
        i += 1
    return s

if __name__ == "__main__":
    f = open(os.path.join(tempfile.gettempdir(), "respawn-compila.lock"), "a+b")
    avisado = False
    while True:
        try:
            f.seek(0)
            msvcrt.locking(f.fileno(), msvcrt.LK_NBLCK, 1)
            break
        except OSError:
            if not avisado:
                print("suave: hay otra compilación en marcha; espero", file=sys.stderr, flush=True)
                avisado = True
            time.sleep(1)
    trabajo = limitar()
    os.environ["CARGO_BUILD_JOBS"] = str(HILOS)
    sys.exit(subprocess.call(recortar(sys.argv[1:])))
