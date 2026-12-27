from django.conf import settings
from django.db import models


class Role(models.TextChoices):
    CUSTOMER = "customer", "Customer"
    SUPPORT = "support", "Support agent"
    MANAGER = "manager", "Store manager"


STAFF_ROLES = frozenset({Role.SUPPORT, Role.MANAGER})


class Profile(models.Model):
    user = models.OneToOneField(
        settings.AUTH_USER_MODEL, on_delete=models.CASCADE, related_name="profile"
    )
    role = models.CharField(max_length=20, choices=Role.choices, default=Role.CUSTOMER)
    phone = models.CharField(max_length=30, blank=True)
    marketing_opt_in = models.BooleanField(default=False)

    def __str__(self) -> str:
        return f"{self.user.get_username()} ({self.get_role_display()})"

    @property
    def is_staff_role(self) -> bool:
        return self.role in STAFF_ROLES


class Address(models.Model):
    user = models.ForeignKey(
        settings.AUTH_USER_MODEL, on_delete=models.CASCADE, related_name="addresses"
    )
    label = models.CharField(max_length=40, default="Home")
    full_name = models.CharField(max_length=120)
    line1 = models.CharField("Address line 1", max_length=200)
    line2 = models.CharField("Address line 2", max_length=200, blank=True)
    city = models.CharField(max_length=100)
    postal_code = models.CharField(max_length=20)
    country = models.CharField(max_length=2, help_text="ISO 3166-1 alpha-2 code, e.g. ES.")
    is_default = models.BooleanField(default=False)

    class Meta:
        ordering = ["-is_default", "label"]
        constraints = [
            models.UniqueConstraint(
                fields=["user"],
                condition=models.Q(is_default=True),
                name="one_default_address_per_user",
            )
        ]

    def __str__(self) -> str:
        return f"{self.label}: {self.line1}, {self.city}"

    def as_text(self) -> str:
        lines = [
            self.full_name,
            self.line1,
            self.line2,
            f"{self.postal_code} {self.city}",
            self.country,
        ]
        return "\n".join(line for line in lines if line)
