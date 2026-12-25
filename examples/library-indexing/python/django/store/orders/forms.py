import uuid

from django import forms

from accounts.models import Address

from .cart import MAX_QUANTITY


class AddToCartForm(forms.Form):
    quantity = forms.IntegerField(min_value=1, max_value=MAX_QUANTITY, initial=1)


class CartLineForm(forms.Form):
    quantity = forms.IntegerField(min_value=0, max_value=MAX_QUANTITY)


class CheckoutForm(forms.Form):
    address = forms.ModelChoiceField(Address.objects.none(), empty_label=None)
    card_number = forms.CharField(
        max_length=23, help_text="Simulated: cards ending in 0002 are declined."
    )
    coupon_code = forms.CharField(max_length=30, required=False)
    # Rendered once per checkout page; a resubmitted form reuses it, so retries never double-charge.
    idempotency_key = forms.CharField(widget=forms.HiddenInput, max_length=64)

    def __init__(self, user, *args, **kwargs) -> None:
        super().__init__(*args, **kwargs)
        self.fields["address"].queryset = user.addresses.all()
        self.fields["address"].initial = user.addresses.filter(is_default=True).first()
        self.fields["idempotency_key"].initial = uuid.uuid4().hex


class ReturnForm(forms.Form):
    reason = forms.CharField(widget=forms.Textarea(attrs={"rows": 3}))

    def __init__(self, lines, *args, **kwargs) -> None:
        super().__init__(*args, **kwargs)
        self.lines = lines
        for line, available in lines:
            self.fields[f"line_{line.pk}"] = forms.IntegerField(
                label=f"{line.product_name} (up to {available})",
                min_value=0,
                max_value=available,
                initial=0,
            )

    def quantities(self) -> dict[int, int]:
        return {line.pk: self.cleaned_data[f"line_{line.pk}"] for line, _ in self.lines}
