def next_url(links):
    """The `next` URL of a parsed `Link` header, or None on the last page."""
    return links.get("next", {}).get("url")
