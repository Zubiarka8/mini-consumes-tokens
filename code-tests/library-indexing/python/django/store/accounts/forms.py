from django import forms
from django.contrib.auth.forms import UserCreationForm
from django.contrib.auth.models import User

from .models import (
    Address,
    Profile,
)


class RegistrationForm(UserCreationForm):
    email = forms.EmailField(required=True)
    first_name = forms.CharField(max_length=150)

    class Meta(UserCreationForm.Meta):
        model = User
        fields = ["username", "email", "first_name"]

    def clean_email(self) -> str:
        email = self.cleaned_data["email"].lower()
        if User.objects.filter(email__iexact=email).exists():
            raise forms.ValidationError("An account with this email already exists.")
        return email


class ProfileForm(forms.ModelForm):
    class Meta:
        model = Profile
        fields = ["phone", "marketing_opt_in"]


class AddressForm(forms.ModelForm):
    class Meta:
        model = Address
        fields = [
            "label",
            "full_name",
            "line1",
            "line2",
            "city",
            "postal_code",
            "country",
            "is_default",
        ]

    def clean_country(self) -> str:
        country = self.cleaned_data["country"].upper()
        if not country.isalpha() or len(country) != 2:
            raise forms.ValidationError("Use a two-letter country code.")
        return country
