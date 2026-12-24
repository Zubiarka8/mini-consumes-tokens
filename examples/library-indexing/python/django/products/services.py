from .models import Product

def search_products(query):
    products = Product.objects.order_by("name")
    return products.filter(name__icontains=query) if query else products
