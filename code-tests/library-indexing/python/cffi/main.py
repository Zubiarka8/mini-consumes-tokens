from interop.config import library_name
from interop.declarations import declare_api

def main():
    declare_api()
    return library_name()

if __name__ == "__main__":
    main()
