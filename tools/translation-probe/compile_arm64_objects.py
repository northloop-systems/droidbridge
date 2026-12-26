#!/usr/bin/env python3
"""Compile only authored AArch64 probe objects with LLVM 19."""

import ctypes as C
import sys
from pathlib import Path

root = Path(__file__).resolve().parent
llvm = C.CDLL(sys.argv[1])
out = Path(sys.argv[2]).resolve()
p = C.c_void_p
s = C.c_char_p
i = C.c_int


def api(name, returns, *args):
    fn = getattr(llvm, "LLVM" + name)
    fn.restype = returns
    fn.argtypes = args
    return fn


for part in ("TargetInfo", "Target", "TargetMC", "AsmParser", "AsmPrinter"):
    api("InitializeAArch64" + part, None)()

context = api("ContextCreate", p)()
triple = b"aarch64-linux-android"
target = p()
message = s()
select = api("GetTargetFromTriple", i, s, C.POINTER(p), C.POINTER(s))
if select(triple, C.byref(target), C.byref(message)):
    raise ValueError(message.value.decode())
machine = api("CreateTargetMachine", p, p, s, s, s, i, i, i)(
    target, triple, b"generic", b"", 2, 2, 0
)
try:
    sources = [Path(arg) for arg in sys.argv[3:]]
    if not sources:
        sources = [root / "src" / f"{name}.ll" for name in ("probe", "companion", "linux_guest_harness")]
    for file in sources:
        name = file.stem
        source = file.read_bytes()
        buffer = api("CreateMemoryBufferWithMemoryRangeCopy", p, s, C.c_size_t, s)(
            source, len(source), name.encode()
        )
        module = p()
        parse = api("ParseIRInContext", i, p, p, C.POINTER(p), C.POINTER(s))
        if parse(context, buffer, C.byref(module), C.byref(message)):
            raise ValueError(message.value.decode())
        try:
            path = C.create_string_buffer(str(out / f"{name}.o").encode())
            emit = api("TargetMachineEmitToFile", i, p, p, C.POINTER(C.c_char), i, C.POINTER(s))
            if emit(machine, module, path, 1, C.byref(message)):
                raise ValueError(message.value.decode())
        finally:
            api("DisposeModule", None, p)(module)
finally:
    api("DisposeTargetMachine", None, p)(machine)
    api("ContextDispose", None, p)(context)
