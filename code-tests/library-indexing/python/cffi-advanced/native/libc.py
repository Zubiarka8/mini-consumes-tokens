"""Inline ABI mode: load the C library already in the process."""
from cffi import FFI

ffi = FFI()
ffi.cdef("""
    size_t strlen(const char *s);
    char *getenv(const char *name);
""")
C = ffi.dlopen(None)


def c_strlen(text):
    return C.strlen(text.encode())


def env(name):
    value = C.getenv(name.encode())
    return None if value == ffi.NULL else ffi.string(value).decode()
