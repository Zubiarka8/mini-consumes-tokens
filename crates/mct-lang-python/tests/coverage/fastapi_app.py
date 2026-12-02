from fastapi import FastAPI
from pydantic import BaseModel

api = FastAPI()


class Item(BaseModel):
    name: str
    price: float = 0.0


@api.get("/items/{item_id}")
async def read_item(item_id: int) -> Item:
    return Item(name=str(item_id))


@api.post("/items")
async def create_item(item: Item) -> Item:
    return item
