#!/usr/bin/env python3
"""Arena-side check of an explicitly shared disposable synthetic connection file.

Never prints/writes the URL or bearer token. Never follows redirects. Not a client
for the planned relay API. This requires a live, user-consented Windows probe.
"""
import argparse
import json
import re
import time
import urllib.error
import urllib.request
from pathlib import Path


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def validate(data, now, stopped=False):
    if data.get("kind") != "synthetic_only_tunnel_connection" or data.get("studio_access") is not False:
        raise ValueError("Not a synthetic-only connection file")
    if not re.fullmatch(r"https://[a-z0-9]+(?:-[a-z0-9]+)*\.trycloudflare\.com/probe", data.get("url", "")):
        raise ValueError("Unexpected endpoint; only the fixed Quick Tunnel probe route is accepted")
    if not re.fullmatch(r"[a-f0-9]{64}", data.get("bearer_token", "")):
        raise ValueError("Invalid token encoding")
    expires = data.get("expires_unix_seconds")
    if type(expires) is not int or expires > now + 20 * 60 or (not stopped and expires <= now):
        raise ValueError("Connection expired or has an invalid lifetime")
    expected = data.get("expected_response", {})
    if expected.get("probe") != "studio-tool-relay-synthetic-only" or not re.fullmatch(r"[a-f0-9]{64}", expected.get("nonce", "")):
        raise ValueError("Invalid synthetic response marker")
    return data


def check(data, stopped=False):
    opener = urllib.request.build_opener(NoRedirect())
    results = []
    wrong = "0" * 64 if data["bearer_token"] != "0" * 64 else "1" * 64
    headers = [("missing", None, 401), ("invalid", "Bearer " + wrong, 401),
               ("valid", "Bearer " + data["bearer_token"], 200)]
    if stopped:
        headers = headers[2:]
    for label, authorization, expected_status in headers:
        status = None
        marker_matches = False
        failure = None
        for _ in range(3 if stopped else 6):
            request = urllib.request.Request(data["url"], headers={"Authorization": authorization} if authorization else {})
            failure = None
            try:
                with opener.open(request, timeout=5) as response:
                    status, body = response.status, response.read(4097)
            except urllib.error.HTTPError as error:
                status, body = error.code, error.read(4097)
            except (OSError, urllib.error.URLError) as error:
                status, body = None, b""
                # Exception type only: network libraries can include full URLs.
                failure = type(error).__name__
            try:
                marker_matches = len(body) <= 4096 and json.loads(body) == data["expected_response"]
            except (ValueError, UnicodeError):
                marker_matches = False
            passed = status == expected_status and (expected_status != 200 or marker_matches)
            if (not stopped and passed) or (stopped and status is not None and status not in (200, 401, 404)):
                break
            time.sleep(1)
        results.append({"auth": label, "status": status, "marker_matches": marker_matches,
                        "failure_type": failure, "passed": passed if not stopped else status is not None and status not in (200, 401, 404)})
    return {"kind": "arena_synthetic_tunnel_check", "studio_access": False,
            "check": "old_token_no_longer_served" if stopped else "external_authenticated_roundtrip",
            "passed": all(r["passed"] for r in results), "results": results,
            "note": "HTTP unavailability after stop is not independent proof of Windows process cleanup" if stopped else "Each auth mode must match its expected status; valid auth must return this run's exact nonce",
            "token_and_url_omitted": True}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("connection", type=Path)
    parser.add_argument("--stopped", action="store_true")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.connection.stat().st_size > 16384:
        raise ValueError("Connection file exceeds 16 KiB")
    data = validate(json.loads(args.connection.read_text(encoding="utf-8-sig")), int(time.time()), args.stopped)
    report = check(data, args.stopped)
    args.output.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(report, indent=2))
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
