from typing import Union

from typing_extensions import Literal, NotRequired, ReadOnly, Required, TypeAlias, TypedDict


class OrderPlaced(TypedDict):
    kind: Literal["placed"]
    id: ReadOnly[str]
    note: NotRequired[str]


class OrderShipped(TypedDict, total=False):
    kind: Required[Literal["shipped"]]
    id: Required[str]
    carrier: str


Event: TypeAlias = Union[OrderPlaced, OrderShipped]
