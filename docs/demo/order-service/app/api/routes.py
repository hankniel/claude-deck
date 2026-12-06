from fastapi import APIRouter, Depends

from app.auth.middleware import verify_token
from app.orders.service import create_order

router = APIRouter()


@router.post("/orders")
def post_orders(req, user=Depends(verify_token)):
    order = create_order(user, req)
    return {"total": order["total"], "currency": order["currency"]}
