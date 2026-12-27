import sys

from archive.sync import sync_folder

if __name__ == "__main__":
    for url in sync_folder(sys.argv[1], "mct-example-archive", "archive-catalog"):
        print(url)
