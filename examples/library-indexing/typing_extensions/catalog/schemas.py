from typing_extensions import NotRequired, TypedDict

class Product(TypedDict):
    name: str
    price: float
    category: NotRequired[str]

def total_prices(products: list[Product]) -> float:
    return sum(product["price"] for product in products)
