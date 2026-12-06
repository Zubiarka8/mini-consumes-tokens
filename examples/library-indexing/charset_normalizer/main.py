from encoding.config import load_settings
from encoding.service import run

def main():
    return run(load_settings())

if __name__ == "__main__":
    main()
