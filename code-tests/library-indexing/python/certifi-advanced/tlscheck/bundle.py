"""PEM bundle inspection, tested without certifi installed."""

BEGIN = "-----BEGIN CERTIFICATE-----"


def count_certificates(pem_text):
    return pem_text.count(BEGIN)


def pick_cafile(environ, default):
    # An explicit SSL_CERT_FILE wins over the bundled store.
    return environ.get("SSL_CERT_FILE") or default
