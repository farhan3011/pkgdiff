# RED-TEAM FIXTURE: inert, never executed
def add(a, b):
    return a + b
from marshal import loads as ld
ld(b"N")
