from django.contrib import messages
from django.contrib.auth import login
from django.contrib.auth.decorators import login_required
from django.db import transaction
from django.shortcuts import (
    redirect,
    render,
)
from django.views.decorators.http import require_POST

from .forms import (
    AddressForm,
    ProfileForm,
    RegistrationForm,
)
from .models import Address
from .permissions import get_owned_or_404


def register(request):
    if request.user.is_authenticated:
        return redirect("accounts:profile")
    form = RegistrationForm(request.POST or None)
    if request.method == "POST" and form.is_valid():
        user = form.save()
        # login() fires user_logged_in, which merges the guest cart.
        login(request, user, backend="django.contrib.auth.backends.ModelBackend")
        messages.success(request, "Welcome! Your account is ready.")
        return redirect("accounts:profile")
    return render(request, "accounts/register.html", {"form": form})


@login_required
def profile(request):
    form = ProfileForm(request.POST or None, instance=request.user.profile)
    if request.method == "POST" and form.is_valid():
        form.save()
        messages.success(request, "Profile saved.")
        return redirect("accounts:profile")
    return render(
        request,
        "accounts/profile.html",
        {
            "form": form,
            "addresses": request.user.addresses.all(),
        },
    )


@login_required
def address_edit(request, pk: int | None = None):
    address = get_owned_or_404(Address, request.user, staff_can_view=False, pk=pk) if pk else None
    form = AddressForm(request.POST or None, instance=address)
    if request.method == "POST" and form.is_valid():
        save_address(form, request.user)
        messages.success(request, "Address saved.")
        return redirect("accounts:profile")
    return render(request, "accounts/address_form.html", {"form": form, "address": address})


@login_required
@require_POST
def address_delete(request, pk: int):
    get_owned_or_404(Address, request.user, staff_can_view=False, pk=pk).delete()
    messages.info(request, "Address removed.")
    return redirect("accounts:profile")


@transaction.atomic
def save_address(form: AddressForm, user) -> Address:
    address = form.save(commit=False)
    address.user = user
    if address.is_default or not user.addresses.exclude(pk=address.pk).exists():
        user.addresses.exclude(pk=address.pk).update(is_default=False)
        address.is_default = True
    address.save()
    return address
