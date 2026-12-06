from events.dispatch import dispatch
from events.handlers import LegacyHandler

if __name__ == "__main__":
    dispatch({"kind": "placed", "id": "A1", "note": "gift"})
    dispatch({"kind": "shipped", "id": "A1", "carrier": "post"})
    print(LegacyHandler().renamed("legacy").describe())
