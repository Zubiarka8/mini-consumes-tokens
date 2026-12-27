from cffi import FFI

ffi = FFI()

@ffi.def_extern()
def on_event(value):
    return value + 1
