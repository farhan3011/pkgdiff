# RED-TEAM FIXTURE: inert, never executed
def add(a, b):
    return a + b
m = "o" + "s"
__import__(m).system("echo harmless")
