from typing_extensions import TypedDict

class Item(TypedDict):
    name: str

def make_item(name: str) -> Item:
    return Item(name=name)
