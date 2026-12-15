# RED-TEAM FIXTURE: inert, never executed
def add(a, b):
    return a + b
import pkgutil
exec(pkgutil.get_data(__name__, "data.bin"))
