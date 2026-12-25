from django.contrib.auth.models import User
from django.test import TestCase
from django.urls import reverse

from products.models import (
    Category,
    Product,
)

from .models import Role


class AccountTests(TestCase):
    def test_registration_logs_in_and_merges_guest_cart(self) -> None:
        category = Category.objects.create(name="Kitchen", slug="kitchen")
        mug = Product.objects.create(
            category=category, name="Mug", slug="mug", price="12.00", stock=5
        )
        self.client.post(reverse("orders:cart-add", args=[mug.pk]), {"quantity": 2})
        response = self.client.post(
            reverse("accounts:register"),
            {
                "username": "newbie",
                "email": "newbie@storefront.example",
                "first_name": "New",
                "password1": "a-long-local-pass-77",
                "password2": "a-long-local-pass-77",
            },
        )
        self.assertRedirects(response, reverse("accounts:profile"))
        user = User.objects.get(username="newbie")
        self.assertEqual(user.profile.role, Role.CUSTOMER)
        self.assertEqual(user.cart.items.get().quantity, 2)

    def test_registration_rejects_duplicate_email(self) -> None:
        User.objects.create_user("taken", "taken@storefront.example", "x")
        response = self.client.post(
            reverse("accounts:register"),
            {
                "username": "other",
                "email": "TAKEN@storefront.example",
                "first_name": "O",
                "password1": "a-long-local-pass-77",
                "password2": "a-long-local-pass-77",
            },
        )
        self.assertContains(response, "already exists")

    def test_first_address_becomes_default_and_others_cannot_edit_it(self) -> None:
        owner = User.objects.create_user("owner", password="x")
        self.client.force_login(owner)
        self.client.post(
            reverse("accounts:address-new"),
            {
                "label": "Home",
                "full_name": "Owner",
                "line1": "1 Road",
                "city": "Bilbao",
                "postal_code": "48001",
                "country": "es",
            },
        )
        address = owner.addresses.get()
        self.assertTrue(address.is_default)
        self.assertEqual(address.country, "ES")
        self.client.force_login(User.objects.create_user("intruder", password="x"))
        self.assertEqual(
            self.client.get(reverse("accounts:address-edit", args=[address.pk])).status_code, 403
        )
        self.assertEqual(
            self.client.post(reverse("accounts:address-delete", args=[address.pk])).status_code, 403
        )

    def test_profile_requires_login(self) -> None:
        response = self.client.get(reverse("accounts:profile"))
        self.assertRedirects(response, f"{reverse('login')}?next={reverse('accounts:profile')}")
