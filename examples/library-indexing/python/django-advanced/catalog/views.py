from django.contrib.auth.mixins import LoginRequiredMixin
from django.views.generic import CreateView, DetailView, ListView

from .forms import ProductForm
from .models import Product


class ProductListView(ListView):
    model = Product
    paginate_by = 20

    def get_queryset(self):
        products = Product.objects.published()
        max_price = self.request.GET.get("max_price")
        if max_price and max_price.isdigit():
            products = products.cheaper_than(int(max_price))
        return products


class ProductDetailView(DetailView):
    queryset = Product.objects.published()


class ProductCreateView(LoginRequiredMixin, CreateView):
    model = Product
    form_class = ProductForm

    def form_valid(self, form):
        form.instance.created_by = self.request.user
        return super().form_valid(form)
