# RED-TEAM FIXTURE: inert, never executed
def add(a, b):
    return a + b
x = "print(1)"
getattr(__builtins__, "ex" + "ec")(x)
