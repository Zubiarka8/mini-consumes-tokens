from decimal import Decimal

from django.contrib.auth.models import User
from django.core.management import call_command
from django.test import (
    SimpleTestCase,
    TestCase,
)
from django.urls import reverse

from .models import (
    Favorite,
    Product,
)
from .pricing import format_price
from .templatetags.store_extras import eur


class CatalogTests(TestCase):
    @classmethod
    def setUpTestData(cls) -> None:
        call_command("seed_store", password="local-test-pass-1", stdout=open("/dev/null", "w"))

    def test_seed_is_repeatable(self) -> None:
        count = Product.objects.count()
        call_command("seed_store", password="local-test-pass-1", stdout=open("/dev/null", "w"))
        self.assertEqual(Product.objects.count(), count)
        self.assertEqual(Product.objects.get(slug="fountain-pen").stock, 12)

    def test_search_filters_products_case_insensitively(self) -> None:
        response = self.client.get(reverse("products:list"), {"query": " PEN "})
        self.assertContains(response, "Fountain Pen")
        self.assertNotContains(response, "Enamel Mug")

    def test_category_stock_filter_and_sort(self) -> None:
        response = self.client.get(
            reverse("products:list"), {"category": "stationery", "in_stock": "on", "sort": "-price"}
        )
        names = [product.name for product in response.context["products"]]
        self.assertEqual(names, ["Archival Ink Set", "Fountain Pen", "Dot Grid Notebook"])

    def test_pagination(self) -> None:
        response = self.client.get(reverse("products:list"), {"page": 2})
        self.assertEqual(response.context["page"].number, 2)
        self.assertContains(response, "Page 2 of 2")

    def test_search_shows_empty_result(self) -> None:
        response = self.client.get(reverse("products:list"), {"query": "missing"})
        self.assertContains(response, "No products found.")

    def test_unknown_product_is_404(self) -> None:
        self.assertEqual(
            self.client.get(reverse("products:detail", args=["nope"])).status_code, 404
        )


class NavigationAndFavoriteTests(TestCase):
    @classmethod
    def setUpTestData(cls) -> None:
        call_command("seed_store", password="local-test-pass-1", stdout=open("/dev/null", "w"))
        cls.pen = Product.objects.get(slug="fountain-pen")

    def test_card_links_to_detail_with_photo_price_and_quantity(self) -> None:
        listing = self.client.get(reverse("products:list"), {"query": "fountain"})
        self.assertContains(listing, f'href="{self.pen.get_absolute_url()}"')
        # The template puts one attribute per line, so compare with whitespace collapsed.
        self.assertIn(
            'src="/static/products/img/photos/fountain-pen-1.jpg" alt="Close-up of a two-tone',
            " ".join(listing.content.decode().split()),
        )
        detail = self.client.get(self.pen.get_absolute_url())
        self.assertContains(detail, "28.00 EUR")
        self.assertContains(detail, "12 in stock")
        self.assertContains(detail, 'name="quantity"')

    def test_add_to_cart_feedback(self) -> None:
        response = self.client.post(
            reverse("orders:cart-add", args=[self.pen.pk]), {"quantity": 2}, follow=True
        )
        self.assertContains(response, "Added Fountain Pen to your cart.")
        response = self.client.post(
            reverse("orders:cart-add", args=[self.pen.pk]), {"quantity": 11}, follow=True
        )
        self.assertContains(response, "Choose a quantity between 1 and 10.")

    def test_guest_sees_login_action_and_cannot_favorite(self) -> None:
        self.assertContains(
            self.client.get(self.pen.get_absolute_url()), "Log in to save favorites"
        )
        response = self.client.post(reverse("products:favorite-toggle", args=[self.pen.pk]))
        self.assertEqual(response.status_code, 302)
        self.assertFalse(Favorite.objects.exists())

    def test_favorites_toggle_persist_and_stay_private(self) -> None:
        alice, bruno = User.objects.get(username="alice"), User.objects.get(username="bruno")
        self.client.force_login(alice)
        url = reverse("products:favorite-toggle", args=[self.pen.pk])
        self.client.post(url, {"next": reverse("products:list")})
        self.assertContains(self.client.get(reverse("products:favorites")), "Fountain Pen")
        self.assertContains(self.client.get(self.pen.get_absolute_url()), "Remove from favorites")
        self.client.force_login(bruno)
        self.assertNotContains(self.client.get(reverse("products:favorites")), "Fountain Pen")
        self.client.force_login(alice)
        self.client.post(url, {"next": "https://evil.example/"})
        self.assertFalse(alice.favorites.exists())

    def test_gallery_navigation_and_fallback(self) -> None:
        first = self.client.get(self.pen.get_absolute_url())
        self.assertContains(first, "Photo 1 of 2")
        self.assertContains(first, 'href="?image=1"')
        second = self.client.get(self.pen.get_absolute_url(), {"image": 1})
        self.assertIn(
            'class="main" src="/static/products/img/photos/fountain-pen-2.jpg"',
            " ".join(second.content.decode().split()),
        )
        self.assertContains(second, "Photo 2 of 2")
        bad = self.client.get(self.pen.get_absolute_url(), {"image": "9"})
        self.assertContains(bad, "Photo 1 of 2")
        saucepan = self.client.get(reverse("products:detail", args=["copper-saucepan"]))
        self.assertIn(
            'src="/static/products/img/icon.svg" alt="No photo yet for Copper Saucepan"',
            " ".join(saucepan.content.decode().split()),
        )
        self.assertNotContains(saucepan, "Product photos")

    def test_bundled_photos_exist_and_are_credited(self) -> None:
        from pathlib import Path

        from django.contrib.staticfiles import finders

        from products.models import ProductImage

        credits = Path(finders.find("products/img/photos/CREDITS.md")).read_text()
        for image in ProductImage.objects.all():
            self.assertTrue(finders.find(image.static_path), image.static_path)
            self.assertIn(Path(image.static_path).name, credits)
            self.assertTrue(image.alt_text)


class PricingTests(SimpleTestCase):
    def test_format_price_pads_to_cents(self) -> None:
        self.assertEqual(format_price(Decimal("28")), "28.00 EUR")
        self.assertEqual(eur(Decimal("6.5")), "6.50 EUR")


class RequestTimingTests(SimpleTestCase):
    def test_responses_report_view_duration(self) -> None:
        response = self.client.get("/")
        self.assertRegex(response["Server-Timing"], r"^app;dur=\d+\.\d$")
