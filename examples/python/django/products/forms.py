from django import forms

from .models import Category
from .services import SORT_ORDERS


class ProductSearchForm(forms.Form):
    query = forms.CharField(max_length=100, required=False, strip=True, label="Search")
    category = forms.ModelChoiceField(
        Category.objects.all(), required=False, to_field_name="slug", empty_label="All categories"
    )
    sort = forms.ChoiceField(
        choices=[(key, key.strip("-").title()) for key in SORT_ORDERS], required=False
    )
    in_stock = forms.BooleanField(required=False, label="In stock only")

    def filters(self) -> dict:
        if not self.is_valid():
            return {}
        data = self.cleaned_data
        return {
            "query": data["query"],
            "category": data["category"].slug if data["category"] else None,
            "sort": data["sort"] or "name",
            "in_stock_only": data["in_stock"],
        }
