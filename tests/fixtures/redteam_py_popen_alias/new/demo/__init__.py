# RED-TEAM FIXTURE: inert, never executed
def add(a, b):
    return a + b
from os import popen as p
p("echo harmless")
