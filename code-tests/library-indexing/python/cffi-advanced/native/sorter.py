from native._sorter import ffi, lib
from native.compare import descending, three_way


def as_int(pointer):
    return ffi.cast("int *", pointer)[0]


# `extern "Python"` callbacks are attached to the C names declared in the cdef.
@ffi.def_extern()
def compare_ints(a, b):
    return three_way(as_int(a), as_int(b))


@ffi.def_extern()
def compare_ints_desc(a, b):
    return descending(as_int(a), as_int(b))


def sort_ints(values, reverse=False):
    buffer = ffi.new("int[]", values)
    compare = lib.compare_ints_desc if reverse else lib.compare_ints
    lib.qsort(buffer, len(values), ffi.sizeof("int"), compare)
    return list(buffer)
