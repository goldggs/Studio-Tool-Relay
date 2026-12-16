#!/usr/bin/env python3
"""Disposable tunnel feasibility probe. No Studio, user files, or persistent token."""
import argparse
import hmac
import http.server
import json
import queue
import re
import secrets
import signal
import subprocess
import threading
import time
import urllib.error
import urllib.request


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cloudflared", required=True, help="verified local executable")
    args = parser.parse_args()
    def stop(_signum, _frame):
        raise KeyboardInterrupt

    signal.signal(signal.SIGTERM, stop)
    token = secrets.token_urlsafe(32)
    payload = b'{"probe":"studio-tool-relay-synthetic-only"}'

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            valid = hmac.compare_digest(self.headers.get("Authorization", "").encode("utf-8"), ("Bearer " + token).encode("utf-8"))
            status = 200 if valid and self.path == "/probe" else 401
            data = payload if status == 200 else b'{"error":"unauthorized"}'
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def log_message(self, *_):
            pass

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    local_checks = []
    for header in [None, "Bearer invalid", "Bearer " + token]:
        request = urllib.request.Request(f"http://127.0.0.1:{server.server_port}/probe", headers={"Authorization": header} if header else {})
        try:
            with urllib.request.urlopen(request, timeout=5) as response:
                status = response.status
        except urllib.error.HTTPError as error:
            status = error.code
        local_checks.append(status)
    process = subprocess.Popen([
        args.cloudflared, "tunnel", "--no-autoupdate", "--protocol", "http2",
        "--edge-ip-version", "4", "--url", f"http://127.0.0.1:{server.server_port}"
    ], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    lines = queue.Queue(maxsize=64)

    def drain():
        for line in process.stdout:
            try:
                lines.put_nowait(line[:4096])
            except queue.Full:
                pass

    threading.Thread(target=drain, daemon=True).start()
    report = {"kind": "disposable_probe", "studio_access": False, "local_auth_statuses": local_checks}
    try:
        end = time.monotonic() + 75
        url = None
        errors = []
        while time.monotonic() < end:
            if process.poll() is not None and lines.empty():
                break
            try:
                line = lines.get(timeout=1)
            except queue.Empty:
                continue
            match = re.search(r"https://[a-z0-9-]+\.trycloudflare\.com", line)
            if match:
                url = match.group(0)
                break
            errors.append(line.strip()[:200])
        if not url:
            report.update(passed=False, stage="tunnel_start", diagnostics=errors[:3]+errors[-3:])
            print(json.dumps(report, indent=2))
            return 1
        # A printed URL is not evidence that origin traffic is ready yet.
        checks = []
        for header in [None, "Bearer invalid", "Bearer " + token]:
            expected = 200 if header == "Bearer " + token else 401
            status, body, failure = None, b"", None
            for _ in range(6):
                request = urllib.request.Request(url + "/probe", headers={"Authorization": header} if header else {})
                try:
                    with urllib.request.urlopen(request, timeout=5) as response:
                        status, body = response.status, response.read(1024)
                except urllib.error.HTTPError as error:
                    status, body = error.code, error.read(1024)
                except (OSError, urllib.error.URLError) as error:
                    status = None
                    failure = type(error).__name__ + ": " + str(getattr(error, "reason", error))[:180]
                if status == expected:
                    break
                time.sleep(1)
            checks.append({"auth": "valid" if expected == 200 else ("missing" if header is None else "invalid"),
                           "status": status, "failure": failure, "passed": status == expected and (expected != 200 or body == payload)})
        report.update(passed=all(check["passed"] for check in checks), stage="https_roundtrip", checks=checks)
        print(json.dumps(report, indent=2))
        return 0 if report["passed"] else 1
    finally:
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(timeout=5)
        server.shutdown()
        server.server_close()


if __name__ == "__main__":
    raise SystemExit(main())
