from packaging.specifiers import SpecifierSet

from lockcheck.pins import parse_pins, pins_from_wheels
from lockcheck.report import status_line, summary
from lockcheck.requirements import parse_requirements


def verdict(requirement, version):
    if version is None:
        return "missing"
    if version.is_prerelease and not requirement.specifier.prereleases:
        return "pre-release"
    return "ok" if version in requirement.specifier else f"needs {requirement.specifier}"


def check(requirement_lines, pin_lines, wheels=()):
    wanted = parse_requirements(requirement_lines)
    pins = {**parse_pins(pin_lines), **pins_from_wheels(wheels)}
    rows, verdicts = [], []
    for name, requirement in sorted(wanted.items()):
        result = verdict(requirement, pins.get(name))
        verdicts.append(result)
        rows.append(status_line(name, str(pins.get(name, "-")), result))
    return rows, summary(verdicts)


def newest_allowed(versions, specifier):
    return max(SpecifierSet(specifier).filter(versions), default=None)
