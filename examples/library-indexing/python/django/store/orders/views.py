from django.contrib import messages
from django.contrib.auth.decorators import login_required
from django.shortcuts import (
    get_object_or_404,
    redirect,
    render,
)
from django.views.decorators.http import require_POST

from accounts.models import Role
from accounts.permissions import (
    get_owned_or_404,
    is_staff_member,
    role_required,
)
from products.inventory import InsufficientStock
from products.models import Product
from promotions.rules import (
    CouponRejected,
    price_quote,
)

from .forms import (
    AddToCartForm,
    CartLineForm,
    CheckoutForm,
    ReturnForm,
)
from .models import (
    Order,
    Shipment,
)
from .payments import PaymentDeclined
from .workflows import (
    CartError,
    CheckoutError,
    CheckoutRequest,
    InvalidTransition,
    ReturnRejected,
    add_item,
    advance_shipment,
    allowed_next,
    cancel_order,
    empty_cart,
    get_cart,
    place_order,
    request_return,
    returnable_quantity,
    set_quantity,
    summarize,
)


def cart_detail(request):
    summary = summarize(get_cart(request, create=False))
    return render(
        request,
        "orders/cart.html",
        {"summary": summary, "quote": price_quote(summary.subtotal, request.user)},
    )


@require_POST
def cart_add(request, product_id: int):
    product = get_object_or_404(Product, pk=product_id)
    form = AddToCartForm(request.POST)
    if not form.is_valid():
        messages.error(request, "Choose a quantity between 1 and 10.")
        return redirect(product)
    try:
        add_item(get_cart(request), product, form.cleaned_data["quantity"], user=request.user)
    except CartError as error:
        messages.error(request, str(error))
        return redirect(product)
    messages.success(request, f"Added {product.name} to your cart.")
    return redirect("orders:cart")


@require_POST
def cart_update(request, product_id: int):
    cart = get_cart(request, create=False)
    item = (
        get_object_or_404(cart.items.select_related("product"), product_id=product_id)
        if cart
        else None
    )
    form = CartLineForm(request.POST)
    if item is None or not form.is_valid():
        messages.error(request, "That cart line could not be updated.")
        return redirect("orders:cart")
    try:
        set_quantity(item, form.cleaned_data["quantity"])
    except CartError as error:
        messages.error(request, str(error))
    return redirect("orders:cart")


@require_POST
def cart_empty(request):
    cart = get_cart(request, create=False)
    removed = empty_cart(cart) if cart else 0
    messages.info(request, f"Removed {removed} line(s) from your cart.")
    return redirect("orders:cart")


@login_required
def checkout(request):
    # A resubmitted form arrives after the cart was emptied; send it to the order it already created.
    retried = Order.objects.filter(
        user=request.user, idempotency_key=request.POST.get("idempotency_key", "")
    ).first()
    if request.method == "POST" and retried:
        return redirect(retried)
    cart = get_cart(request)
    summary = summarize(cart)
    if not summary.items:
        messages.info(request, "Your cart is empty.")
        return redirect("products:list")
    if not request.user.addresses.exists():
        messages.info(request, "Add a shipping address before checking out.")
        return redirect("accounts:address-new")
    form = CheckoutForm(request.user, request.POST or None)
    status = 200
    if request.method == "POST":
        if form.is_valid():
            data = form.cleaned_data
            try:
                order, created = place_order(
                    request.user,
                    cart,
                    CheckoutRequest(
                        address=data["address"],
                        card_number=data["card_number"],
                        idempotency_key=data["idempotency_key"],
                        coupon_code=data["coupon_code"],
                    ),
                )
            except (CheckoutError, CouponRejected, PaymentDeclined, InsufficientStock) as error:
                form.add_error(None, str(error))
            else:
                if created:
                    messages.success(request, f"Thank you! Order {order.number} is confirmed.")
                return redirect(order)
        status = 400
    return render(
        request,
        "orders/checkout.html",
        {
            "form": form,
            "summary": summary,
            "quote": price_quote(summary.subtotal, request.user),
        },
        status=status,
    )


@login_required
def order_list(request):
    orders = Order.objects.filter(user=request.user).select_related("shipment")
    return render(request, "orders/order_list.html", {"orders": orders})


@login_required
def order_detail(request, number: str):
    order = get_owned_or_404(Order, request.user, number=number)
    shipment = getattr(order, "shipment", None)
    return render(
        request,
        "orders/order_detail.html",
        {
            "order": order,
            "shipment": shipment,
            "lines": order.lines.all(),
            "refunds": order.refunds.all(),
            "returns": order.returns.prefetch_related("lines__order_line"),
            "next_statuses": (
                allowed_next(shipment) if shipment and is_staff_member(request.user) else []
            ),
            "is_owner": order.user_id == request.user.pk,
        },
    )


@login_required
@require_POST
def order_cancel(request, number: str):
    order = get_owned_or_404(Order, request.user, staff_can_view=False, number=number)
    try:
        refund = cancel_order(order)
    except CheckoutError as error:
        messages.error(request, str(error))
    else:
        messages.success(
            request, f"Order cancelled. Refund {refund.reference} of {refund.amount} issued."
        )
    return redirect(order)


@login_required
def return_create(request, number: str):
    order = get_owned_or_404(Order, request.user, staff_can_view=False, number=number)
    lines = [(line, returnable_quantity(line)) for line in order.lines.all()]
    form = ReturnForm(
        [(line, available) for line, available in lines if available], request.POST or None
    )
    if request.method == "POST" and form.is_valid():
        try:
            request_return(order, form.quantities(), form.cleaned_data["reason"])
        except ReturnRejected as error:
            form.add_error(None, str(error))
        else:
            messages.success(request, "Return requested. We will refund you once it is approved.")
            return redirect(order)
    return render(request, "orders/return_form.html", {"order": order, "form": form})


@role_required(Role.SUPPORT, Role.MANAGER)
@require_POST
def shipment_advance(request, number: str):
    shipment = get_object_or_404(Shipment, order__number=number)
    try:
        advance_shipment(
            shipment,
            request.POST.get("status", ""),
            note=f"Updated by {request.user.get_username()}",
        )
    except (InvalidTransition, KeyError) as error:
        messages.error(request, str(error))
    return redirect(shipment.order)
