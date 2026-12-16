"""Linux PTY verification. Called by the Rust integration test with built binaries.
No downloads, shell commands, credentials, Studio or network access.
"""
import errno
import fcntl
import os
import pty
import re
import select
import struct
import subprocess
import sys
import tempfile
import termios
import time
from pathlib import Path



class Screen:
    """Small ASCII-only cursor model for the fixture's emitted CSI sequences."""
    def __init__(self):
        self.rows = [[" "] * 100 for _ in range(30)]
        self.x = self.y = 0
        self.pending = ""

    def feed(self, chunk):
        text = self.pending + chunk.decode("ascii", errors="replace")
        self.pending = ""
        while text:
            if text.startswith("\x1b"):
                match = re.match(r"\x1b\[([0-?]*)([ -/]*)([@-~])", text)
                if not match:
                    self.pending = text
                    return
                params, _, command = match.groups()
                values = [int(v or 1) for v in params.split(";")] if not params.startswith("?") else []
                if command in ("H", "f"):
                    self.y = min(29, max(0, (values[0] if values else 1) - 1))
                    self.x = min(99, max(0, (values[1] if len(values) > 1 else 1) - 1))
                elif command == "J" and params == "2":
                    self.rows = [[" "] * 100 for _ in range(30)]
                elif command == "K":
                    self.rows[self.y][self.x:] = [" "] * (100 - self.x)
                text = text[match.end():]
            else:
                c, text = text[0], text[1:]
                if c == "\r":
                    self.x = 0
                elif c == "\n":
                    self.y = min(29, self.y + 1)
                elif c >= " ":
                    self.rows[self.y][self.x] = c
                    self.x = min(99, self.x + 1)

    def contains(self, marker):
        return marker.decode("ascii") in "\n".join("".join(row) for row in self.rows)


def launch(argv):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 100, 0, 0))
    before = termios.tcgetattr(slave)

    def session():
        os.setsid()
        fcntl.ioctl(slave, termios.TIOCSCTTY, 0)

    env = dict(os.environ, TERM="xterm-256color", NO_COLOR="1")
    child = subprocess.Popen(argv, stdin=slave, stdout=slave, stderr=slave,
                             preexec_fn=session, env=env, close_fds=True)
    return child, master, slave, before


def read_more(master, timeout):
    if not select.select([master], [], [], timeout)[0]:
        return b""
    try:
        return os.read(master, 65536)
    except OSError as error:
        if error.errno == errno.EIO:
            return b""
        raise


def finish(child, master, slave, before, output):
    deadline = time.monotonic() + 10
    while child.poll() is None and time.monotonic() < deadline:
        output += read_more(master, 0.1)
    if child.poll() is None:
        child.kill()
        child.wait()
        raise AssertionError("terminal child failed to stop")
    while select.select([master], [], [], 0)[0]:
        chunk = read_more(master, 0)
        if not chunk:
            break
        output += chunk
    assert termios.tcgetattr(slave) == before, "TTY attributes not restored"
    assert b"\x1b[?1049h" in output, "alternate screen not entered"
    assert b"\x1b[?1049l" in output, "alternate screen not left"
    assert b"\x1b[?2004l" in output, "bracketed paste not disabled"
    assert b"PRIVATE-PANIC-PAYLOAD" not in output, "panic payload leaked"
    return output


def probe(binary, mode, expected):
    child, master, slave, before = launch([binary, mode])
    try:
        finish(child, master, slave, before, b"")
        assert child.returncode == expected, (mode, child.returncode)
    finally:
        if child.poll() is None:
            child.kill()
            child.wait()
        os.close(master)
        os.close(slave)


def workflow(binary):
    with tempfile.TemporaryDirectory(prefix="relay-ui-pty-") as directory:
        config = Path(directory) / "config.yaml"
        child, master, slave, before = launch([binary, "--mock", "--ascii", "--config", str(config)])
        output = b""
        screen = Screen()

        def until(marker):
            nonlocal output
            segment = b""
            deadline = time.monotonic() + 10
            while not screen.contains(marker) and time.monotonic() < deadline:
                chunk = read_more(master, 0.1)
                segment += chunk
                output += chunk
                screen.feed(chunk)
                if child.poll() is not None:
                    break
            assert screen.contains(marker), "UI did not reach expected state: " + repr(marker)

        try:
            until(b"Mock ready.")
            os.write(master, b"n")
            until(b"Synthetic mock requests")
            os.write(master, b"\x1b[B\r")
            until(b"mock-001")
            os.write(master, b"\rR")
            until(b"Reject note")
            os.write(master, b"Limit edit scope\t\r")
            until(b"Rejected")
            os.write(master, b"p")
            until(b"Permissions draft")
            os.write(master, b"3s")
            until(b"atomically saved")
            assert config.exists(), "configuration was not persisted"
            assert "mock_slow: deny" in config.read_text(encoding="utf-8"), "wrong policy persisted"
            os.write(master, b"q")
            finish(child, master, slave, before, output)
            assert child.returncode == 0, child.returncode
        finally:
            if child.poll() is None:
                child.kill()
                child.wait()
            os.close(master)
            os.close(slave)


def main():
    probe_binary, app_binary = sys.argv[1:]
    for mode, expected in (("ok", 0), ("error", 2), ("panic", 101)):
        probe(probe_binary, mode, expected)
        print("PTY restoration:", mode, "passed")
    workflow(app_binary)
    print("PTY mock review/note/policy-save/quit workflow: passed")


if __name__ == "__main__":
    main()
