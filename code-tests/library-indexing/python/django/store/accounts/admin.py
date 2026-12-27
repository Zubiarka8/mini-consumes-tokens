from django.contrib import admin
from django.contrib.auth.admin import UserAdmin as BaseUserAdmin
from django.contrib.auth.models import User

from .models import (
    Address,
    Profile,
)


class ProfileInline(admin.StackedInline):
    model = Profile
    can_delete = False


class AddressInline(admin.TabularInline):
    model = Address
    extra = 0


class UserAdmin(BaseUserAdmin):
    inlines = [ProfileInline, AddressInline]
    list_display = ["username", "email", "role", "is_staff"]
    list_filter = ["profile__role", "is_staff", "is_active"]

    @admin.display(ordering="profile__role")
    def role(self, user) -> str:
        return user.profile.get_role_display()


admin.site.unregister(User)
admin.site.register(User, UserAdmin)
