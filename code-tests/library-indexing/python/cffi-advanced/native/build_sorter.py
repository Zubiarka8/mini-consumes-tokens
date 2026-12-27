"""Out-of-line API mode: run this script to compile the `native._sorter` module."""
from cffi import FFI

ffibuilder = FFI()
ffibuilder.cdef("""
    void qsort(void *base, size_t nmemb, size_t size,
               int (*compar)(const void *, const void *));
    extern "Python" int compare_ints(const void *, const void *);
    extern "Python" int compare_ints_desc(const void *, const void *);
""")
ffibuilder.set_source("native._sorter", "#include <stdlib.h>")


def build():
    ffibuilder.compile(verbose=True)


if __name__ == "__main__":
    build()
