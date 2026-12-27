from app import detect

def run(settings):
    return detect(settings["content"].encode())
