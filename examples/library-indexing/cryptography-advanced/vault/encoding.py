"""Envelope encoding, tested without cryptography installed."""
import base64
import json


def pack(fields):
    return base64.urlsafe_b64encode(json.dumps(fields, sort_keys=True).encode())


def unpack(blob):
    return json.loads(base64.urlsafe_b64decode(blob))


def b64(data):
    return base64.urlsafe_b64encode(data).decode()


def unb64(text):
    return base64.urlsafe_b64decode(text.encode())
