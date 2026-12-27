import sys

from feeds.client import FeedClient

if __name__ == "__main__":
    client = FeedClient("https://feeds.example.com", sys.argv[1])
    for item in client.all_items("news"):
        print(item["id"])
