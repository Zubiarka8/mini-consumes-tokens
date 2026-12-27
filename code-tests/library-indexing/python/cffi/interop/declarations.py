from app import ffi

def declare_api():
    ffi.cdef("extern \"Python\" int on_event(int value);")
