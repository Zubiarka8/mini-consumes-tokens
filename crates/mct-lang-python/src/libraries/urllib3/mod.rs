//! urllib3 (HTTP client and connection pools) application patterns through
//! the shared Python parser: pool, retry and timeout objects are calls with
//! the import's module, and caught errors are references.

use mct_core::RelationKind::{Calls, References};

use crate::libraries::{evidence, has_relation, module, parse, relation};

const SOURCE: &str = r#"import urllib3
from urllib3.exceptions import MaxRetryError, NewConnectionError
from urllib3.util import Retry, Timeout

RETRIES = Retry(total=3, backoff_factor=0.5, status_forcelist=(502, 503))


class ApiClient:
    def __init__(self, base_url):
        self.base_url = base_url
        self.pool = urllib3.PoolManager(retries=RETRIES, timeout=Timeout(connect=2.0, read=5.0))

    def get_json(self, path):
        try:
            response = self.pool.request("GET", self.base_url + path)
        except (MaxRetryError, NewConnectionError):
            return None
        return response.json()


def disable_warnings():
    urllib3.disable_warnings(urllib3.exceptions.InsecureRequestWarning)
"#;

#[test]
fn urllib3_pools_retries_and_errors_are_indexed() {
    let parsed = parse("app/api.py", SOURCE);
    // Module-level and constructor-argument configuration objects.
    assert_eq!(
        module(&parsed, "api", Calls, "Retry").as_deref(),
        Some("util")
    );
    assert_eq!(
        module(&parsed, "__init__", Calls, "Timeout").as_deref(),
        Some("util")
    );
    assert_eq!(
        module(&parsed, "__init__", Calls, "PoolManager").as_deref(),
        Some("urllib3")
    );
    assert_eq!(
        module(&parsed, "disable_warnings", Calls, "disable_warnings").as_deref(),
        Some("urllib3")
    );
    // Both caught errors are references with their import's module.
    for error in ["MaxRetryError", "NewConnectionError"] {
        assert_eq!(
            module(&parsed, "get_json", References, error).as_deref(),
            Some("exceptions")
        );
    }
    // A request through a field and the response's `json()` carry no
    // module claim.
    relation(&parsed, "get_json", Calls, "request");
    assert!(evidence(&parsed, "get_json", Calls, "json").is_some_and(|t| t.member));
    // Not modeled: a dotted class passed as a value
    // (`urllib3.exceptions.InsecureRequestWarning`) records no reference.
    assert!(!has_relation(&parsed, References, "InsecureRequestWarning"));
}
