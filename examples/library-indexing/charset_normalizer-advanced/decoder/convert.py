from decoder.detect import UndecodableError, describe, guess_file
from decoder.policy import needs_review, target_name


def convert_file(path):
    match = guess_file(path)
    target = target_name(path)
    # `output()` re-encodes the decoded text, UTF-8 by default.
    target.write_bytes(match.output())
    return target, describe(match)


def convert_all(paths):
    converted, review, failed = [], [], []
    for path in paths:
        try:
            target, info = convert_file(path)
        except UndecodableError:
            failed.append(path)
            continue
        converted.append(target)
        if needs_review(info["encoding"]):
            review.append((path, info))
    return converted, review, failed
