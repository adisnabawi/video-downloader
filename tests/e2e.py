"""Talks to the installed helper program as a browser does, and downloads a small video.

python3 tests/e2e.py PROGRAM DOWNLOADS_FOLDER
"""
import functools
import http.server
import json
import os
import struct
import subprocess
import sys
import tempfile
import threading
from pathlib import Path

program, downloads = sys.argv[1], Path(sys.argv[2])


class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *_):
        pass


with tempfile.TemporaryDirectory() as web:
    subprocess.run([os.environ.get("FFMPEG", "ffmpeg"), "-v", "error", "-f", "lavfi", "-i", "testsrc=d=2:s=320x240", "-f", "lavfi", "-i", "sine=d=2",
                    "-shortest", "-pix_fmt", "yuv420p", f"{web}/clip.mp4"], check=True)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=web))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    p = subprocess.Popen([program, "chrome-extension://hgmgninjhjgiplidammccbbajmppcfpn/"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    limit = threading.Timer(90, p.kill)
    limit.daemon = True
    limit.start()

    def send(message):
        body = json.dumps(message).encode()
        p.stdin.write(struct.pack("=I", len(body)) + body)
        p.stdin.flush()

    def receive():
        head = p.stdout.read(4)
        assert head, "The program stopped"
        return json.loads(p.stdout.read(struct.unpack("=I", head)[0]))

    source = {"url": f"http://127.0.0.1:{server.server_port}/clip.mp4"}
    send({"cmd": "inspect", "req": 1, "candidates": [source]})
    reply = receive()
    assert reply.get("video", {}).get("title") == "clip", reply
    send({"cmd": "download", "id": "a", "source": source, "title": "e2e: Muat Turun \u00e9", "quality": "best"})
    while (reply := receive())["status"] == "running":
        pass
    assert reply["status"] == "done", reply
    saved = Path(reply["path"])
    assert saved.parent == downloads and saved.stat().st_size > 1000, reply
    saved.unlink()
    p.stdin.close()
    assert p.wait(20) == 0
    server.shutdown()
print("Downloaded a video end to end")
