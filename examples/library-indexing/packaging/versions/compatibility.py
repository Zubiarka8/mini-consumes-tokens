from packaging.specifiers import SpecifierSet
from packaging.version import Version

def compatible_versions(versions, requirement):
    specifier = SpecifierSet(requirement)
    return sorted((Version(value) for value in versions if Version(value) in specifier))
