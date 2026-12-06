"""Notification templates rendered with :mod:`string`."""

from __future__ import annotations

from dataclasses import dataclass
from string import Template

from store.common.errors import NotFoundError, ValidationError


@dataclass(frozen=True)
class NotificationTemplate:
    name: str
    subject: str
    body: str

    def render(self, **values: object) -> tuple[str, str]:
        try:
            subject = Template(self.subject).substitute(values)
            body = Template(self.body).substitute(values)
        except KeyError as error:
            raise ValidationError(f"template {self.name} needs value {error}") from error
        return subject, body


class TemplateRegistry:
    def __init__(self) -> None:
        self._templates: dict[str, NotificationTemplate] = {}

    def register(self, template: NotificationTemplate) -> None:
        self._templates[template.name] = template

    def get(self, name: str) -> NotificationTemplate:
        if name not in self._templates:
            raise NotFoundError("notification template", name)
        return self._templates[name]

    def names(self) -> list[str]:
        return sorted(self._templates)


def default_templates() -> list[NotificationTemplate]:
    return [
        NotificationTemplate("welcome", "Welcome, $name", "Hello $name, your account is ready."),
        NotificationTemplate("order_placed", "Order $order_id confirmed",
                             "Thank you $name. Your order $order_id totals $total."),
        NotificationTemplate("order_cancelled", "Order $order_id cancelled",
                             "Hello $name, order $order_id was cancelled."),
        NotificationTemplate("order_shipped", "Order $order_id shipped",
                             "Hello $name, order $order_id is on its way."),
        NotificationTemplate("return_approved", "Return $return_id approved",
                             "Hello $name, we will refund $amount."),
    ]
