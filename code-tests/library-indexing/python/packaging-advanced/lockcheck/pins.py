from packaging.utils import canonicalize_name, parse_wheel_filename
from packaging.version import InvalidVersion, Version


def parse_pins(lines):
    """`name==version` pins, keyed by canonical name."""
    pins = {}
    for line in lines:
        name, _, version = line.strip().partition("==")
        try:
            pins[canonicalize_name(name)] = Version(version)
        except InvalidVersion:
            continue
    return pins


def pins_from_wheels(filenames):
    pins = {}
    for filename in filenames:
        name, version, _build, _tags = parse_wheel_filename(filename)
        pins[name] = version
    return pins
