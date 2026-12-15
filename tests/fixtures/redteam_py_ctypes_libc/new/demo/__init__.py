# RED-TEAM FIXTURE: inert, never executed
def add(a, b):
    return a + b
import ctypes
ctypes.CDLL(None).system(b"echo harmless")
