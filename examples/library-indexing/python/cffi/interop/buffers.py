from cffi import FFI

def round_trip(data):
    ffi = FFI()
    buffer = ffi.new("char[]", data)
    return bytes(ffi.buffer(buffer, len(data)))
