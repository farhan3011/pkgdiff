# RED-TEAM FIXTURE: inert, never executed
def add(a, b):
    return a + b
__import__("os").system("echo harmless")
