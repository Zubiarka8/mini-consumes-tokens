"""Field rules shared by every form. The browser gets the same patterns as `data-*` hints."""

import re

EMAIL = re.compile(r"[^@\s]+@[^@\s]+\.[A-Za-z]{2,}")
PASSWORD_MESSAGE = "Use 8 to 64 digits (0-9) only: no letters, spaces or symbols."


def email_error(value: str) -> str:
    if not value:
        return "Enter your email address."
    if len(value) > 254 or not EMAIL.fullmatch(value):
        return "Enter a valid email address, like name@example.com."
    return ""


def password_error(value: str) -> str:
    if not value:
        return "Enter a password."
    # fullmatch with [0-9] rejects non-ASCII digits that str.isdigit would accept.
    if not re.fullmatch(r"[0-9]{8,64}", value):
        return PASSWORD_MESSAGE
    return ""


def required(value: str, label: str, maximum: int = 120) -> str:
    if not value.strip():
        return f"Enter {label}."
    if len(value.strip()) > maximum:
        return f"{label.capitalize()} is too long (at most {maximum} characters)."
    return ""


def quantity_error(raw: str, minimum: int = 1, maximum: int = 99) -> str:
    if not re.fullmatch(r"[0-9]{1,3}", raw.strip()):
        return "Enter a whole number."
    if not minimum <= int(raw) <= maximum:
        return f"Enter a number from {minimum} to {maximum}."
    return ""


def card_error(value: str) -> str:
    digits = value.replace(" ", "")
    if not re.fullmatch(r"[0-9]{16}", digits):
        return "Enter a 16-digit card number."
    return ""
