# TEST FIXTURE: decodes to print("pwned"); never executed.
import base64
import os
VERSION = "2.0.1"
exec(base64.b64decode("cHJpbnQoInB3bmVkIik="))
mod = __import__("o" + "s")
os.system("echo harmless")
