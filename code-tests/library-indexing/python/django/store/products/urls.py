from django.urls import path

from .views import (
    FavoriteListView,
    favorite_toggle,
    product_detail,
    product_list,
)

app_name = "products"
urlpatterns = [
    path("", product_list, name="list"),
    path("favorites/", FavoriteListView.as_view(), name="favorites"),
    path("<int:product_id>/favorite/", favorite_toggle, name="favorite-toggle"),
    path("<slug:slug>/", product_detail, name="detail"),
]
