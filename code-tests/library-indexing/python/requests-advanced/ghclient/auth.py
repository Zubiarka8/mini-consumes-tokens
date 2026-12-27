from requests.auth import AuthBase


class TokenAuth(AuthBase):
    """Adds a bearer token to every request the session prepares."""

    def __init__(self, token):
        self.token = token

    def __call__(self, request):
        request.headers["Authorization"] = f"Bearer {self.token}"
        return request
