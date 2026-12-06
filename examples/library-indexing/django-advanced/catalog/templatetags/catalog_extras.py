from django import template

from ..pricing import format_eur

register = template.Library()


@register.filter
def eur(price_cents):
    return format_eur(price_cents)
