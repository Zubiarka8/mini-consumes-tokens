from django.contrib import admin

from .models import (
    Coupon,
    CouponRedemption,
    Membership,
    MembershipPlan,
)


@admin.register(MembershipPlan)
class MembershipPlanAdmin(admin.ModelAdmin):
    list_display = ["name", "code", "monthly_fee", "discount_percent", "free_shipping"]


@admin.register(Membership)
class MembershipAdmin(admin.ModelAdmin):
    list_display = ["user", "plan", "started_at", "expires_at"]
    list_filter = ["plan"]
    search_fields = ["user__username", "user__email"]


@admin.register(Coupon)
class CouponAdmin(admin.ModelAdmin):
    list_display = [
        "code",
        "kind",
        "value",
        "min_subtotal",
        "members_only",
        "valid_until",
        "is_active",
        "used",
    ]
    list_filter = ["kind", "members_only", "is_active"]
    search_fields = ["code"]

    @admin.display(description="Redemptions")
    def used(self, coupon: Coupon) -> int:
        return coupon.redemptions.count()


@admin.register(CouponRedemption)
class CouponRedemptionAdmin(admin.ModelAdmin):
    list_display = ["coupon", "user", "order", "redeemed_at"]
    readonly_fields = ["coupon", "user", "order", "redeemed_at"]
