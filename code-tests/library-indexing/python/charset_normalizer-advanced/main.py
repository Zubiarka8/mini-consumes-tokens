import sys
from pathlib import Path

from decoder.convert import convert_all
from decoder.detect import best_guess, describe

if __name__ == "__main__":
    print(describe(best_guess("Bсеки човек има право на образование.".encode("cp1251"))))
    print(convert_all([Path(arg) for arg in sys.argv[1:]]))
