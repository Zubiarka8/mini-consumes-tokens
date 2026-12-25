from charset_normalizer import from_bytes, from_path, is_binary

from decoder.policy import acceptable


class UndecodableError(ValueError):
    pass


def best_guess(payload, encodings=None):
    # `cp_isolation` limits the candidates; `explain` stays off in production.
    matches = from_bytes(payload, cp_isolation=encodings, threshold=0.2, explain=False)
    best = matches.best()
    if best is None or not acceptable(best.encoding, best.chaos):
        raise UndecodableError("no plausible encoding")
    return best


def describe(match):
    return {
        "encoding": match.encoding,
        "language": match.language,
        "chaos": round(match.chaos, 3),
        "coherence": round(match.coherence, 3),
        "alternatives": match.could_be_from_charset,
    }


def guess_file(path):
    if is_binary(str(path)):
        raise UndecodableError(f"{path} is binary")
    best = from_path(path).best()
    if best is None:
        raise UndecodableError(str(path))
    return best
