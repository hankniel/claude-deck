import time

import jwt
from fastapi import Header, HTTPException

KEY = "change-me"


def verify_token(authorization: str = Header()):
    claims = jwt.decode(authorization.removeprefix("Bearer "), KEY, algorithms=["HS256"])
    if claims["exp"] < time.time():
        raise HTTPException(401, "token expired")
    return claims["sub"]
