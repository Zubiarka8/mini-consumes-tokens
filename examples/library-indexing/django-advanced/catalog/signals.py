from django.db.models.signals import post_save
from django.dispatch import receiver

from .models import PriceChange, Product


@receiver(post_save, sender=Product)
def record_price(sender, instance, created, **kwargs):
    last = instance.price_changes.order_by("-changed_at").first()
    if created or last is None or last.price_cents != instance.price_cents:
        PriceChange.objects.create(product=instance, price_cents=instance.price_cents)
