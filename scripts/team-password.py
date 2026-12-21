#!/usr/bin/env python3
"""Configure password login for an existing Matchduck server without changing its certificate."""
import argparse
import base64
import getpass
import hashlib
import json
import os
from pathlib import Path
import tempfile
import warnings


def encode(data):
    return base64.urlsafe_b64encode(data).decode("ascii").rstrip("=")


def configure(path, password):
    if not 12 <= len(password) or len(password.encode()) > 512 or password != password.strip() or password.startswith("md1."):
        raise ValueError("Use 12 or more characters, up to 512 bytes, without outer spaces or the md1. prefix.")
    data = json.loads(path.read_bytes())
    if not all(data.get(k) for k in ("secret", "key", "certificate")):
        raise ValueError("Expected the server's existing .pairing file.")
    salt = os.urandom(16)
    digest = hashlib.pbkdf2_hmac("sha256", password.encode(), salt, 600_000, 32)
    data["password"] = {"salt": encode(salt), "hash": encode(digest)}
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as out:
        out.write(json.dumps(data).encode())
        out.flush()
        os.fsync(out.fileno())
    os.replace(out.name, path)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pairing", type=Path)
    args = parser.parse_args()
    warnings.simplefilter("error", getpass.GetPassWarning)
    password = getpass.getpass("New team password (at least 12 characters): ")
    if password != getpass.getpass("Repeat password: "):
        raise SystemExit("Passwords differ. Nothing changed.")
    try:
        configure(args.pairing, password)
    except ValueError as error:
        raise SystemExit(str(error))
    print("Password saved. Restart the server to activate it and disable the old code.")
