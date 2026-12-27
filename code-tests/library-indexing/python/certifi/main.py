from certificates.config import load_settings
from certificates.service import run

def main():
    return run(load_settings())

if __name__ == "__main__":
    main()
