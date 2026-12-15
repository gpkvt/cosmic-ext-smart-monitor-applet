#!/usr/bin/env python3
"""One-time interactive Blink OAuth/2FA setup. No password is persisted."""
import asyncio
import fcntl
import getpass
import json
import logging
import os
from pathlib import Path
import tempfile

from aiohttp import ClientSession
from blinkpy.auth import Auth, BlinkTwoFARequiredError


async def login(path):
    email = input("Blink email: ").strip()
    password = getpass.getpass("Blink password: ")
    async with ClientSession() as session:
        auth = Auth({"username": email, "password": password}, no_prompt=True, session=session)
        try:
            await auth.startup()
        except BlinkTwoFARequiredError:
            code = getpass.getpass("Blink verification code: ").strip()
            if not await auth.complete_2fa_login(code):
                raise RuntimeError("Verification failed")
        if not auth.token or not auth.refresh_token or not auth.region_id or not auth.account_id:
            raise RuntimeError("Incomplete Blink session")
        data = {
            "token": auth.token,
            "refresh_token": auth.refresh_token,
            "hardware_id": auth.hardware_id,
            "expiration_date": auth.expiration_date,
            "region_id": str(auth.region_id),
            "account_id": str(auth.account_id),
        }
        fd, tmp = tempfile.mkstemp(prefix=".blink-session-", dir=path.parent)
        try:
            with os.fdopen(fd, "w") as out:
                json.dump(data, out)
                out.flush()
                os.fsync(out.fileno())
            os.replace(tmp, path)
        finally:
            if os.path.exists(tmp):
                os.unlink(tmp)


def main():
    # Upstream debug messages may contain sensitive response data.
    logging.disable(logging.CRITICAL)
    path = Path.home() / ".config/cosmic_smartenergy_monitor.blink.json"
    path.parent.mkdir(parents=True, exist_ok=True)
    fd = os.open(path.with_suffix(".lock"), os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, "r+") as lock:
        info = os.fstat(lock.fileno())
        if info.st_uid != os.getuid() or info.st_mode & 0o077:
            raise RuntimeError("Blink session lock must be private")
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        asyncio.run(login(path))
    print("Blink session saved. Enable Blink in the applet's connection settings.")


if __name__ == "__main__":
    try:
        main()
    except (Exception, KeyboardInterrupt):
        # Do not print exception details: they may include credentials.
        raise SystemExit("Blink login failed. Check your credentials, verification code, network and blinkpy version.")
