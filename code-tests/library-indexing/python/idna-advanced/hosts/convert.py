import idna
import idna.codec  # noqa: F401  registers the "idna2008" codec

from hosts.split import is_ascii


class HostError(ValueError):
    pass


def to_ascii(name):
    """UTS 46 mapping first, as the docs advise for user input."""
    if is_ascii(name):
        return name.lower()
    try:
        return idna.encode(name, uts46=True).decode("ascii")
    except idna.IDNABidiError as exc:
        raise HostError(f"mixed direction: {name}") from exc
    except idna.IDNAError as exc:
        raise HostError(str(exc)) from exc


def to_unicode(name):
    return idna.decode(name)


def label_forms(label):
    a_label = idna.alabel(label)
    return a_label.decode("ascii"), idna.ulabel(a_label)


def codec_round_trip(name):
    return name.encode("idna2008").decode("idna2008")
