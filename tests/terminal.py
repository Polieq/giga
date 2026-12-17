"""Exercise the built release binary with a Linux pseudo-terminal."""
import fcntl
import os
from pathlib import Path
import pty
import select
import struct
import subprocess
import tempfile
import termios
import time

binary = Path(__file__).resolve().parents[1] / "target/release/giga"


def resize(fd, w, h):
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", h, w, 0, 0))


def expect(fd, marker):
    data = b""
    until = time.monotonic() + 3
    while time.monotonic() < until:
        if select.select([fd], [], [], 0.1)[0]:
            data += os.read(fd, 65536)
            if marker in data:
                return data
    raise AssertionError((marker, data[-400:]))


with tempfile.TemporaryDirectory() as tmp:
    file = Path(tmp) / "sample.py"
    file.write_bytes(b"abc\r\nvalue value\r\n")
    master, slave = pty.openpty()
    resize(slave, 90, 25)
    original = termios.tcgetattr(slave)
    proc = subprocess.Popen(
        [binary, "+3", file], stdin=slave, stdout=slave, stderr=slave,
        env=dict(os.environ, XDG_CONFIG_HOME=tmp),
    )
    try:
        startup = expect(master, b"Ln 3, Col 1")
        assert b"\x1b[?1006h" in startup and b"\x1b[?1002h" in startup
        os.write(master, b"val")
        expect(master, b"Tab Accept")
        os.write(master, b"\t\r\x1b[200~" + "test".encode() + b"\x1b[201~\x13")
        expect(master, b"Saved ")
        assert file.read_bytes() == "abc\r\nvalue value\r\nvalue\r\ntest".encode()
        # SGR positions are one-based. Line 2 starts in screen column 4.
        os.write(master, b"\x1b[<0;4;3M\x1b[<0;4;3m")
        expect(master, b"Ln 2, Col 1 ")
        os.write(master, b"\x1b[1;5C")
        expect(master, b"Ln 2, Col 7 ")
        os.write(master, b"\x1b[1;5D")
        expect(master, b"Ln 2, Col 1 ")
        os.write(master, b"\x05")
        expect(master, b"Ln 2, Col 12 ")
        for delete_word in (b"\x08", b"\x1b[127;5u", b"\x1b[27;5;127~", b"\x1b\x7f"):
            os.write(master, delete_word)
            expect(master, b"Ln 2, Col 7 ")
            os.write(master, b"\x1a")
            expect(master, b"Ln 2, Col 12 ")
        os.write(master, b"\x7f")
        expect(master, b"Ln 2, Col 11 ")
        os.write(master, b"\x1a")
        expect(master, b"Ln 2, Col 12 ")
        os.write(master, b"\x1b[<0;4;3M\x1b[<32;9;3M\x1b[<0;9;3m")
        expect(master, b"[mark]")
        os.write(master, b"\x1b[<0;4;2M\x1b[<0;4;2m")
        expect(master, b"Ln 1, Col 1 ")
        resize(slave, 34, 8)
        expect(master, b"\x1b[8;1H")
        resize(slave, 96, 22)
        expect(master, b"\x1b[22;1H")
        os.write(master, b"\x02")
        expect(master, b"Browse")
        os.write(master, b"\x1bs")
        expect(master, b"GIGA  /  Settings")
        os.write(master, b"\x1b[C\x13")
        expect(master, b"Settings saved")
        assert 'theme = "ocean"' in (Path(tmp) / "giga/config.toml").read_text()
        os.write(master, b"Ddemo\r")
        expect(master, b"Created ")
        assert (Path(tmp) / "demo").is_dir()
        os.write(master, b"x")
        expect(master, b"Delete demo?")
        os.write(master, b"y")
        expect(master, b"Deleted")
        assert not (Path(tmp) / "demo").exists()
        os.write(master, b"\x02\x07")
        expect(master, b"Keyboard shortcuts")
        os.write(master, b" x\x18")
        expect(master, b"Save changes?")
        os.write(master, b"n")
        cleanup = expect(master, b"\x1b[?1049l")
        assert b"\x1b[?1002l" in cleanup and b"\x1b[?1006l" in cleanup
        assert proc.wait(timeout=2) == 0
        assert original == termios.tcgetattr(slave)
        print("Release terminal smoke test passed")
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        os.close(master)
        os.close(slave)


# Give the real binary isolated wl-clipboard stand-ins. Neither this process
# nor any child should touch the user's desktop clipboard during testing.
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    clipboard = root / "clipboard"
    file = root / "doc.txt"
    file.write_bytes(b"alpha beta\r\ntail")
    for name, body in [
        ("wl-copy", 'test "$1" = --type || exit 1\ncat > "$TEST_CLIPBOARD"'),
        ("wl-paste", 'test "$1" = --no-newline || exit 1\ncat "$TEST_CLIPBOARD"'),
    ]:
        tool = root / name
        tool.write_text("#!/bin/sh\n" + body + "\n")
        tool.chmod(0o700)
    env = dict(os.environ, PATH=tmp + os.pathsep + os.environ["PATH"],
               TEST_CLIPBOARD=str(clipboard), XDG_CONFIG_HOME=tmp,
               WAYLAND_DISPLAY="giga-isolated")
    env.pop("DISPLAY", None)
    master, slave = pty.openpty()
    resize(slave, 90, 25)
    proc = subprocess.Popen([binary, file], stdin=slave, stdout=slave, stderr=slave, env=env)
    try:
        expect(master, b"Ln 1, Col 1 ")
        os.write(master, b"\x1b[1;2C\x1b[1;2C\x1b[1;2D\x03")
        expect(master, b"Copied to system clipboard")
        assert clipboard.read_bytes() == b"a"
        os.write(master, b"\x1b[1;2B\x1b[1;2A\x1b[1;2B\x0b")
        expect(master, b"Cut to system clipboard")
        assert clipboard.read_bytes() == b"lpha beta\r\nt"
        clipboard.write_bytes("雪\nç\n".encode())
        os.write(master, b"\x16\x13")
        expect(master, b"Saved ")
        assert file.read_bytes() == "a雪\r\nç\r\nail".encode()
        os.write(master, b"\x1b[1;6C\x1b6")
        expect(master, b"Copied to system clipboard")
        assert clipboard.read_bytes() == b"ail"
        clipboard.write_bytes(b"!")
        os.write(master, b"\x15\x13")
        expect(master, b"Saved ")
        assert file.read_bytes().endswith(b"ail!")
        os.write(master, b"\x18")
        expect(master, b"\x1b[?1049l")
        assert proc.wait(timeout=2) == 0
        print("Shift selection and clipboard smoke test passed")
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        os.close(master)
        os.close(slave)
