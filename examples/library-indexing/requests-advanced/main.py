import os

from ghclient.client import GitHubClient
from ghclient.transport import build_session


def main():
    with build_session(os.environ["GITHUB_TOKEN"]) as session:
        client = GitHubClient(session)
        repo = client.repo("psf", "requests")
        print(repo.full_name, repo.stars)
        for issue in client.issues("psf", "requests"):
            print(issue.number, issue.title)


if __name__ == "__main__":
    main()
