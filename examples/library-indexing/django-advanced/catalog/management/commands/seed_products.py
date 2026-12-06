from django.contrib.auth import get_user_model
from django.core.management.base import BaseCommand

from catalog.models import Product


class Command(BaseCommand):
    help = "Create a few published products owned by the first superuser."

    def add_arguments(self, parser):
        parser.add_argument("--count", type=int, default=3)

    def handle(self, *args, count, **options):
        owner = get_user_model().objects.filter(is_superuser=True).first()
        if owner is None:
            self.stderr.write("Create a superuser first.")
            return
        for number in range(1, count + 1):
            Product.objects.get_or_create(
                name=f"Sample {number}",
                defaults={"price_cents": number * 500, "is_published": True, "created_by": owner},
            )
        self.stdout.write(self.style.SUCCESS(f"Seeded {count} products."))
