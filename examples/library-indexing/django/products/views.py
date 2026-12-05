from django.shortcuts import render
from .forms import ProductSearchForm
from .services import search_products

def product_list(request):
    form = ProductSearchForm(request.GET)
    query = form.cleaned_data["query"] if form.is_valid() else ""
    return render(request, "products/list.html", {"products": search_products(query), "form": form})
