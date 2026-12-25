from django.contrib.auth.models import User
from django.core.management import call_command
from django.test import TestCase
from django.urls import reverse

from .rules import active_membership


class MembershipTests(TestCase):
    @classmethod
    def setUpTestData(cls) -> None:
        call_command("seed_store", password="local-test-pass-1", stdout=open("/dev/null", "w"))

    def test_join_with_simulated_payment_and_decline(self) -> None:
        alice = User.objects.get(username="alice")
        self.client.force_login(alice)
        response = self.client.post(
            reverse("promotions:join", args=["basic"]),
            {"card_number": "4000000000000002"},
            follow=True,
        )
        self.assertContains(response, "declined")
        self.assertIsNone(active_membership(alice))
        self.client.post(
            reverse("promotions:join", args=["basic"]), {"card_number": "4242424242424242"}
        )
        self.assertEqual(active_membership(alice).plan.code, "basic")
        self.client.post(reverse("promotions:cancel"))
        self.assertIsNone(active_membership(alice))
