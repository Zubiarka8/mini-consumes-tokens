from cryptography.fernet import Fernet

def cipher(key):
    return Fernet(key)
