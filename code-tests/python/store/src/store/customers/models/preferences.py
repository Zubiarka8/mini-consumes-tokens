"""Customer preferences."""

from __future__ import annotations

from dataclasses import dataclass, field

from store.constants import DEFAULT_CURRENCY


@dataclass
class Preferences:
    language: str = "en"
    currency: str = DEFAULT_CURRENCY
    marketing_opt_in: bool = False
    notification_channels: set[str] = field(default_factory=lambda: {"console"})
    preferred_shipping_method: str | None = None

    def wants_channel(self, channel_name: str) -> bool:
        return channel_name in self.notification_channels

    def toggle_marketing(self) -> bool:
        self.marketing_opt_in = not self.marketing_opt_in
        return self.marketing_opt_in
