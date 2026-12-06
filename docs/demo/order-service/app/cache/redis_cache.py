import hashlib
import json

import redis

client = redis.Redis()


def cache_key(prefix, *parts):
    raw = json.dumps(parts, default=str, sort_keys=True)
    return f"{prefix}:{hashlib.sha1(raw.encode()).hexdigest()}"


def get_or_set(key, ttl, fn):
    hit = client.get(key)
    if hit is not None:
        return json.loads(hit)
    value = fn()
    client.setex(key, ttl, json.dumps(value, default=str))
    return value
