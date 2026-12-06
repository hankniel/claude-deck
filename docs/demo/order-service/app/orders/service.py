from app.db.repo import save
from app.events.publisher import publish
from app.pricing.engine import quote


def create_order(user, req):
    validate_items(req.items)
    q = quote(req.items, req.currency)
    order = {"user_id": user.id, "items": req.items, "total": q["total"], "currency": q["currency"], "status": "new"}
    save("orders", order)
    publish("order.created", order)
    return order


def cancel_order(user, order):
    if order["user_id"] != user.id:
        raise PermissionError(order["id"])
    order["status"] = "cancelled"
    save("orders", order)


def validate_items(items):
    if not items:
        raise ValueError("empty order")
    for i in items:
        if i.qty <= 0:
            raise ValueError(f"bad qty for {i.sku}")
