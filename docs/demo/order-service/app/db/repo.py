from contextlib import contextmanager

import psycopg


@contextmanager
def session():
    with psycopg.connect() as conn:
        yield conn


def save(table, row):
    cols = ", ".join(row)
    marks = ", ".join(["%s"] * len(row))
    with session() as s:
        s.execute(f"INSERT INTO {table} ({cols}) VALUES ({marks})", list(row.values()))


def query(sql, *args):
    with session() as s:
        return s.execute(sql, args).fetchall()
