from http_client.config import load_settings
from http_client.service import run

def main():
    return run(load_settings())

if __name__ == "__main__":
    main()
