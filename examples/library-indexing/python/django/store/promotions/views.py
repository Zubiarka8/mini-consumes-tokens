from datetime import timedelta

from django.contrib import messages
from django.contrib.auth.decorators import login_required
from django.db import transaction
from django.shortcuts import (
    get_object_or_404,
    redirect,
    render,
)
from django.utils import timezone
from django.views.decorators.http import require_POST

from orders.payments import (
    PaymentDeclined,
    gateway,
)

from .models import (
    Membership,
    MembershipPlan,
)
from .rules import active_membership

MEMBERSHIP_DAYS = 30


def plan_list(request):
    return render(
        request,
        "promotions/plans.html",
        {
            "plans": MembershipPlan.objects.all(),
            "membership": active_membership(request.user),
        },
    )


@login_required
@require_POST
def join_plan(request, code: str):
    plan = get_object_or_404(MembershipPlan, code=code)
    key = f"membership:{request.user.pk}:{plan.code}:{timezone.now():%Y%m}"
    try:
        result = gateway.charge(plan.monthly_fee, request.POST.get("card_number", ""), key)
    except PaymentDeclined as error:
        messages.error(request, str(error))
        return redirect("promotions:plans")
    now = timezone.now()
    with transaction.atomic():
        Membership.objects.update_or_create(
            user=request.user,
            defaults={
                "plan": plan,
                "started_at": now,
                "expires_at": now + timedelta(days=MEMBERSHIP_DAYS),
                "payment_reference": result.reference,
            },
        )
    messages.success(request, f"You are now a {plan.name} member.")
    return redirect("promotions:plans")


@login_required
@require_POST
def cancel_membership(request):
    deleted, _ = Membership.objects.filter(user=request.user).delete()
    messages.info(request, "Membership cancelled." if deleted else "You have no membership.")
    return redirect("promotions:plans")
