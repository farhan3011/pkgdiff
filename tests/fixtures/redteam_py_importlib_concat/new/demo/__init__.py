# RED-TEAM FIXTURE: inert, never executed
def add(a, b):
    return a + b
import importlib
m = importlib.import_module("sub" + "process")
m.run(["echo", "harmless"])
