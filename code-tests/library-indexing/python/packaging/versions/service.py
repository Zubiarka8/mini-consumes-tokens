from app import parse_version

def run(settings):
    return parse_version(settings["version"])
