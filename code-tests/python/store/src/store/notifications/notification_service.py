"""Renders templates and dispatches them to channels."""

from __future__ import annotations

import asyncio

from store.common.errors import NotFoundError
from store.customers.models.customer import Customer
from store.customers.repositories.customer_repository import CustomerRepository
from store.notifications.channels import Notification, NotificationChannel
from store.notifications.templates import TemplateRegistry


class NotificationService:
    def __init__(self, templates: TemplateRegistry, customers: CustomerRepository) -> None:
        self._templates = templates
        self._customers = customers
        self._channels: dict[str, NotificationChannel] = {}
        self.outbox: list[Notification] = []

    def add_channel(self, channel: NotificationChannel) -> None:
        self._channels[channel.name] = channel

    def channel(self, name: str) -> NotificationChannel:
        if name not in self._channels:
            raise NotFoundError("notification channel", name)
        return self._channels[name]

    def notify(self, customer: Customer, template_name: str, **values: object) -> list[Notification]:
        template = self._templates.get(template_name)
        subject, body = template.render(name=customer.first_name, **values)
        sent: list[Notification] = []
        for channel_name in sorted(customer.preferences.notification_channels):
            if channel_name not in self._channels:
                continue
            notification = Notification(customer.email, subject, body, channel_name)
            self._channels[channel_name].send(notification)
            sent.append(notification)
        self.outbox.extend(sent)
        return sent

    def notify_by_id(self, customer_id: str, template_name: str, **values: object) -> list[Notification]:
        return self.notify(self._customers.get(customer_id), template_name, **values)

    async def notify_many(self, customers: list[Customer], template_name: str) -> int:
        """Send the same template to several customers concurrently."""
        template = self._templates.get(template_name)

        async def send_one(customer: Customer) -> int:
            subject, body = template.render(name=customer.first_name)
            count = 0
            for channel_name in sorted(customer.preferences.notification_channels):
                channel = self._channels.get(channel_name)
                if channel is not None:
                    await channel.send_async(Notification(customer.email, subject, body, channel_name))
                    count += 1
            return count

        results = await asyncio.gather(*(send_one(customer) for customer in customers))
        return sum(results)
