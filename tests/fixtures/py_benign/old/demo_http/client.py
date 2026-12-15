import os
import requests

TIMEOUT = 5


def get(url):
    return requests.get(url, timeout=TIMEOUT, headers={"x-debug": os.environ.get("DEBUG", "")})
