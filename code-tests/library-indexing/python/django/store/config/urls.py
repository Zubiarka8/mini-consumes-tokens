from django.contrib import admin
from django.contrib.auth import views as auth_views
from django.urls import (
    include,
    path,
)
from django.views.generic import RedirectView

admin.site.site_header = "Storefront administration"

urlpatterns = [
    path("", RedirectView.as_view(pattern_name="products:list", permanent=False), name="home"),
    path("admin/", admin.site.urls),
    path("login/", auth_views.LoginView.as_view(), name="login"),
    path("logout/", auth_views.LogoutView.as_view(), name="logout"),
    path("account/", include("accounts.urls")),
    path("products/", include("products.urls")),
    path("memberships/", include("promotions.urls")),
    path("", include("orders.urls")),
]
