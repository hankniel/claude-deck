"""Pricing: rules from the database, discounts in priority order, currency conversion."""

from decimal import Decimal

from app.cache.redis_cache import cache_key, get_or_set
from app.db.repo import query
from app.pricing.fx import convert


def quote(items, currency="VND"):
    key = cache_key("quote", items, currency)
    return get_or_set(key, ttl=60, fn=lambda: compute_quote(items, currency))


def compute_quote(items, currency):
    rules = load_rules()
    subtotal = sum(i.price * i.qty for i in items)
    total = apply_discounts(subtotal, rules)
    return {"total": convert(total, "VND", currency), "currency": currency}


def apply_discounts(amount, rules):
    for r in sorted(rules, key=lambda r: r.priority):
        amount -= r.discount(amount)
    return max(amount, Decimal(0))


def load_rules():
    rows = query("SELECT * FROM pricing_rules WHERE active")
    return [Rule.from_row(r) for r in rows]


class Rule:
    def __init__(self, priority, percent, cap):
        self.priority = priority
        self.percent = percent
        self.cap = cap

    @staticmethod
    def from_row(row):
        return Rule(row["priority"], Decimal(row["percent"]), Decimal(row["cap"]))

    def discount(self, amount):
        return min(amount * self.percent / 100, self.cap)
