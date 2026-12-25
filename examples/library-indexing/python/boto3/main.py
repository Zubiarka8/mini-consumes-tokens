from storage.config import load_settings
from storage.service import run

def main():
    return run(load_settings())

if __name__ == "__main__":
    main()
