"""Starts a dev server on its own data folder and calls its commands; shared by the scripts here."""

import json
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def build():
    """Builds the dev server from the working tree and returns the binary."""
    print("\n== cargo build -p dev-server")
    subprocess.run(["cargo", "build", "--locked", "-p", "dev-server"], cwd=ROOT, check=True)
    return ROOT / "target" / "debug" / ("dev-server.exe" if sys.platform == "win32" else "dev-server")


class Refused(Exception):
    pass


class Server:
    def __init__(self, name, binary, port, out):
        self.name, self.binary, self.port = name, binary, port
        self.data = out / f"data-{name}"
        self.log = out / f"server-{name}.log"
        self.process = None

    def start(self):
        self.process = subprocess.Popen(
            [str(self.binary), "--port", str(self.port), "--data", str(self.data)],
            stdout=self.log.open("a"),
            stderr=subprocess.STDOUT,
        )
        for _ in range(100):
            if self.process.poll() is not None:
                sys.exit(f"dev server {self.name} stopped; see {self.log}")
            try:
                self.call("status")
                return
            except (urllib.error.URLError, ConnectionError):
                time.sleep(0.1)
        sys.exit(f"dev server {self.name} doesn't answer on port {self.port}")

    def stop(self):
        if self.process and self.process.poll() is None:
            self.process.terminate()
            self.process.wait(timeout=30)

    def call(self, command, args=None):
        request = urllib.request.Request(
            f"http://127.0.0.1:{self.port}/api/{command}",
            data=json.dumps(args).encode() if args is not None else b"",
            headers={"Content-Type": "application/json"},
            method="POST",
        )
        try:
            with urllib.request.urlopen(request, timeout=600) as response:
                return json.load(response)
        except urllib.error.HTTPError as error:
            raise Refused(f"{self.name} {command}: {json.load(error).get('error')}") from None
