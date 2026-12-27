from django import template

from ..pricing import format_price

register = template.Library()


@register.filter
def eur(amount) -> str:
    return format_price(amount)
