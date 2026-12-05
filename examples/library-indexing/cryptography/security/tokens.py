from cryptography.fernet import Fernet

def encrypt_message(key, message):
    return Fernet(key).encrypt(message.encode("utf-8"))

def decrypt_message(key, token):
    return Fernet(key).decrypt(token).decode("utf-8")
