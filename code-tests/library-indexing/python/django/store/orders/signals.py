from django.contrib.auth.signals import user_logged_in
from django.dispatch import receiver

from .workflows import merge_session_cart


@receiver(user_logged_in)
def merge_guest_cart_on_login(sender, request, user, **kwargs) -> None:
    if request is not None:
        merge_session_cart(request, user)
