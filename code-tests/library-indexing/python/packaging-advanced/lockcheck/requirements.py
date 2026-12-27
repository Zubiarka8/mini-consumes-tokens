from packaging.markers import default_environment
from packaging.requirements import InvalidRequirement, Requirement
from packaging.utils import canonicalize_name


def parse_requirements(lines, environment=None):
    """Requirements that apply here, keyed by canonical name."""
    env = environment or default_environment()
    wanted = {}
    for line in lines:
        line = line.split("#", 1)[0].strip()
        if not line:
            continue
        try:
            requirement = Requirement(line)
        except InvalidRequirement:
            continue
        if requirement.marker is None or requirement.marker.evaluate(env):
            wanted[canonicalize_name(requirement.name)] = requirement
    return wanted
