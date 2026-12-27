from dataclasses import dataclass


@dataclass(frozen=True)
class Repo:
    full_name: str
    stars: int
    default_branch: str


@dataclass(frozen=True)
class Issue:
    number: int
    title: str
    labels: tuple


def parse_repo(data):
    return Repo(data["full_name"], data.get("stargazers_count", 0), data["default_branch"])


def parse_issue(data):
    labels = tuple(label["name"] for label in data.get("labels", []))
    return Issue(data["number"], data["title"], labels)
