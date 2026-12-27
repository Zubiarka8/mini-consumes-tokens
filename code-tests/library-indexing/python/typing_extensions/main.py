from catalog.config import load_settings
from catalog.service import run

def main():
    return run(load_settings())

if __name__ == "__main__":
    main()
