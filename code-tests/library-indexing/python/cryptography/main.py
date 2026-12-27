from security.config import load_settings
from security.service import run

def main():
    return run(load_settings())

if __name__ == "__main__":
    main()
