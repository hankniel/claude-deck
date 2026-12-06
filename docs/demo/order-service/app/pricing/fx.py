from decimal import Decimal

RATES = {"VND": Decimal(1), "USD": Decimal(1) / Decimal(25_400)}


def convert(amount, src, dst):
    if src == dst:
        return amount
    return round(amount / RATES[src] * RATES[dst], 2)
