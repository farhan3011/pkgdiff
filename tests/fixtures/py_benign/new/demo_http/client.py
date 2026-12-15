"""HTTP helper. v3.0.1: longer timeout."""
import os

import requests

TIMEOUT = 30


def get(url):
    return requests.get(url, timeout=TIMEOUT, headers={"x-debug": os.environ.get("DEBUG", "")})
