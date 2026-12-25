from django.contrib import (
    admin,
    messages,
)
from django.db import transaction

from .inventory import restock
from .models import (
    Category,
    Favorite,
    Product,
    ProductImage,
    StockMovement,
)


@admin.register(Category)
class CategoryAdmin(admin.ModelAdmin):
    prepopulated_fields = {"slug": ["name"]}


class StockMovementInline(admin.TabularInline):
    model = StockMovement
    extra = 0
    readonly_fields = ["delta", "reason", "reference", "created_at"]
    can_delete = False


class ProductImageInline(admin.TabularInline):
    model = ProductImage
    extra = 0


@admin.register(Favorite)
class FavoriteAdmin(admin.ModelAdmin):
    list_display = ["user", "product", "created_at"]
    search_fields = ["user__username", "product__name"]


@admin.register(Product)
class ProductAdmin(admin.ModelAdmin):
    list_display = ["name", "category", "price", "stock", "is_active", "members_only"]
    list_filter = ["category", "is_active", "members_only"]
    search_fields = ["name", "slug"]
    prepopulated_fields = {"slug": ["name"]}
    readonly_fields = ["stock"]
    inlines = [ProductImageInline, StockMovementInline]
    actions = ["restock_ten"]

    @admin.action(description="Restock 10 units")
    def restock_ten(self, request, queryset) -> None:
        with transaction.atomic():
            for product in queryset.select_for_update():
                restock(product, 10, reference=f"admin:{request.user.pk}")
        self.message_user(request, f"Restocked {queryset.count()} products.", messages.SUCCESS)
