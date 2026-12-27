from django.contrib import messages
from django.contrib.auth.decorators import login_required
from django.contrib.auth.mixins import LoginRequiredMixin
from django.shortcuts import (
    get_object_or_404,
    redirect,
    render,
)
from django.utils.http import url_has_allowed_host_and_scheme
from django.views.decorators.http import require_POST
from django.views.generic import ListView

from orders.forms import AddToCartForm

from .forms import ProductSearchForm
from .models import (
    Favorite,
    Product,
)
from .services import (
    paginate,
    search_products,
)


def product_list(request):
    form = ProductSearchForm(request.GET)
    page = paginate(
        search_products(**form.filters()).prefetch_related("images"), request.GET.get("page")
    )
    query_string = request.GET.copy()
    query_string.pop("page", None)
    return render(
        request,
        "products/list.html",
        {
            "form": form,
            "page": page,
            "products": page.object_list,
            "query_string": query_string.urlencode(),
            "favorite_ids": favorite_ids(request.user),
        },
    )


def product_detail(request, slug: str):
    product = get_object_or_404(Product.objects.available().select_related("category"), slug=slug)
    gallery = product.gallery()
    active = request.GET.get("image", "0")
    active = int(active) if active.isdigit() and int(active) < len(gallery) else 0
    return render(
        request,
        "products/detail.html",
        {
            "product": product,
            "form": AddToCartForm(),
            "favorite_ids": favorite_ids(request.user),
            "gallery": gallery,
            "active": active,
            "photo": gallery[active],
        },
    )


def favorite_ids(user) -> set[int]:
    if not user.is_authenticated:
        return set()
    return set(user.favorites.values_list("product_id", flat=True))


@login_required
@require_POST
def favorite_toggle(request, product_id: int):
    product = get_object_or_404(Product.objects.available(), pk=product_id)
    deleted, _ = Favorite.objects.filter(user=request.user, product=product).delete()
    if not deleted:
        Favorite.objects.create(user=request.user, product=product)
    messages.success(
        request,
        f"{'Removed' if deleted else 'Saved'} {product.name} {'from' if deleted else 'to'} favorites.",
    )
    next_url = request.POST.get("next", "")
    if url_has_allowed_host_and_scheme(
        next_url, {request.get_host()}, require_https=request.is_secure()
    ):
        return redirect(next_url)
    return redirect(product)


class FavoriteListView(LoginRequiredMixin, ListView):
    template_name = "products/favorites.html"
    context_object_name = "favorites"

    def get_queryset(self):
        favorites = self.request.user.favorites.select_related("product")
        return favorites.prefetch_related("product__images")
