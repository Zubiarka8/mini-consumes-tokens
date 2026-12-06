import sys

from tlscheck.context import bundle_info
from tlscheck.probe import fetch_status, peer_subject

if __name__ == "__main__":
    print(bundle_info())
    for host in sys.argv[1:]:
        print(host, peer_subject(host), fetch_status(f"https://{host}/"))
