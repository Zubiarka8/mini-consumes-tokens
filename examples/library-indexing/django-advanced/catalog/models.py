from django.conf import settings
from django.db import models
from django.urls import reverse

from .pricing import slug_for, with_vat


class ProductQuerySet(models.QuerySet):
    def published(self):
        return self.filter(is_published=True)

    def cheaper_than(self, price_cents):
        return self.filter(price_cents__lt=price_cents)


class Product(models.Model):
    name = models.CharField(max_length=120)
    slug = models.SlugField(unique=True, blank=True)
    price_cents = models.PositiveIntegerField()
    is_published = models.BooleanField(default=False)
    created_by = models.ForeignKey(settings.AUTH_USER_MODEL, on_delete=models.PROTECT, related_name="products")

    objects = ProductQuerySet.as_manager()

    class Meta:
        ordering = ["name"]

    def __str__(self):
        return self.name

    def save(self, *args, **kwargs):
        if not self.slug:
            self.slug = slug_for(self.name)
        super().save(*args, **kwargs)

    def get_absolute_url(self):
        return reverse("catalog:detail", kwargs={"slug": self.slug})

    @property
    def gross_cents(self):
        return with_vat(self.price_cents)


class PriceChange(models.Model):
    product = models.ForeignKey(Product, on_delete=models.CASCADE, related_name="price_changes")
    price_cents = models.PositiveIntegerField()
    changed_at = models.DateTimeField(auto_now_add=True)
