import sys
from pathlib import Path

from lockcheck.check import check, newest_allowed

if __name__ == "__main__":
    rows, result = check(Path(sys.argv[1]).read_text().splitlines(), Path(sys.argv[2]).read_text().splitlines())
    print("\n".join(rows))
    print(result)
    print(newest_allowed(["1.0", "2.0rc1", "1.4"], ">=1.1"))
