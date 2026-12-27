"""Decision rules, tested without charset_normalizer installed."""

TRUSTED = {"utf_8", "ascii", "cp1252", "latin_1"}


def acceptable(encoding, chaos, max_chaos=0.2):
    return encoding is not None and chaos <= max_chaos


def needs_review(encoding):
    return encoding not in TRUSTED


def target_name(path):
    return path.with_suffix(path.suffix + ".utf8")
