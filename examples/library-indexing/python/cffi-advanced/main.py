from native.libc import c_strlen, env
from native.sorter import sort_ints

if __name__ == "__main__":
    print(sort_ints([5, 1, 4]), sort_ints([5, 1, 4], reverse=True))
    print(c_strlen("cffi"), env("HOME"))
