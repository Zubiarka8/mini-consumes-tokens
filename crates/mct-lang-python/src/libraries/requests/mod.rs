//! Requests (HTTP for humans) application patterns through the shared
//! Python parser: sessions, adapters, custom auth classes, response hooks
//! passed as function values and caught errors.

use mct_core::RelationKind::{Calls, Extends, Imports, References};

use crate::libraries::{evidence, module, parse, relation};

const SOURCE: &str = r#"import requests
from requests.adapters import HTTPAdapter
from requests.auth import AuthBase
from requests.exceptions import HTTPError, Timeout
from urllib3.util import Retry


class TokenAuth(AuthBase):
    def __init__(self, token):
        self.token = token

    def __call__(self, request):
        request.headers["Authorization"] = f"Bearer {self.token}"
        return request


def log_response(response, *args, **kwargs):
    print(response.status_code)


def build_session(token):
    session = requests.Session()
    session.auth = TokenAuth(token)
    session.mount("https://", HTTPAdapter(max_retries=Retry(total=3)))
    session.hooks["response"].append(log_response)
    return session


def fetch_user(session, user_id):
    try:
        response = session.get(f"/users/{user_id}", timeout=5, hooks={"response": log_response})
        response.raise_for_status()
    except (HTTPError, Timeout):
        return None
    return response.json()


def ping(url):
    return requests.head(url, allow_redirects=True).ok
"#;

#[test]
fn requests_sessions_auth_hooks_and_errors_are_indexed() {
    let parsed = parse("app/client.py", SOURCE);
    // A custom auth class extends `requests.auth.AuthBase`.
    assert_eq!(
        module(&parsed, "TokenAuth", Extends, "AuthBase").as_deref(),
        Some("auth")
    );
    let call = parsed
        .symbols
        .iter()
        .find(|s| s.name == "__call__")
        .expect("__call__");
    assert_eq!(call.parent.as_deref(), Some("TokenAuth"));
    // Module-level API and adapter configuration.
    assert_eq!(
        module(&parsed, "build_session", Calls, "Session").as_deref(),
        Some("requests")
    );
    assert_eq!(
        module(&parsed, "ping", Calls, "head").as_deref(),
        Some("requests")
    );
    assert_eq!(
        module(&parsed, "build_session", Calls, "HTTPAdapter").as_deref(),
        Some("adapters")
    );
    assert_eq!(
        module(&parsed, "build_session", Calls, "Retry").as_deref(),
        Some("util")
    );
    // A response hook is a function value: appended to `session.hooks` and
    // passed in a `hooks={…}` dict, both reference this file's function.
    for from in ["build_session", "fetch_user"] {
        let hook = evidence(&parsed, from, References, "log_response").expect("path");
        assert_eq!(hook.path.as_deref(), Some("app/client.py"), "{from}");
    }
    // Caught errors are references; session and response methods are
    // member calls.
    for error in ["HTTPError", "Timeout"] {
        assert_eq!(
            module(&parsed, "fetch_user", References, error).as_deref(),
            Some("exceptions")
        );
    }
    for method in ["get", "raise_for_status", "json"] {
        assert!(
            evidence(&parsed, "fetch_user", Calls, method).is_some_and(|t| t.member),
            "{method}"
        );
    }
    relation(&parsed, "build_session", Calls, "TokenAuth");
    relation(&parsed, "client", Imports, "requests");
}
