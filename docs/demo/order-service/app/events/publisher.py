import json

from kafka import KafkaProducer

producer = KafkaProducer()


def publish(topic, payload):
    key = str(payload.get("user_id", "")).encode()
    producer.send(topic, json.dumps(payload, default=str).encode(), key=key)
    producer.flush(timeout=2)
