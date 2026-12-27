from app import cipher

def run(settings):
    return cipher(settings["key"].encode())
