from django.contrib import admin

from .models import PriceChange, Product


class PriceChangeInline(admin.TabularInline):
    model = PriceChange
    extra = 0
    readonly_fields = ["price_cents", "changed_at"]


@admin.register(Product)
class ProductAdmin(admin.ModelAdmin):
    list_display = ["name", "price_cents", "is_published"]
    list_filter = ["is_published"]
    prepopulated_fields = {"slug": ["name"]}
    inlines = [PriceChangeInline]
    actions = ["publish"]

    @admin.action(description="Publish selected products")
    def publish(self, request, queryset):
        queryset.update(is_published=True)
