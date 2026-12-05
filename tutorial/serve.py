#!/usr/bin/env python3
"""Serves the yked tutorial on http://127.0.0.1:8765, opens it in the browser, and keeps its
ticks in progress.json.

Only this folder is served, only on this machine. `make tutorial` runs it.
"""

import http.server
import json
import pathlib
import sys
import threading
import webbrowser

HERE = pathlib.Path(__file__).resolve().parent
PROGRESS = HERE / "progress.json"
PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8765


class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args, **kwargs):
        super().__init__(*args, directory=str(HERE), **kwargs)

    def do_GET(self):
        if self.path != "/progress.json":
            return super().do_GET()
        body = PROGRESS.read_bytes() if PROGRESS.exists() else b"{}"
        self.reply(200, body)

    def do_PUT(self):
        if self.path != "/progress.json":
            return self.reply(404, b"{}")
        length = int(self.headers.get("Content-Length", 0))
        try:
            ticks = json.loads(self.rfile.read(length))
            if not isinstance(ticks, dict):
                raise ValueError("not an object")
            ticks = {str(key): True for key, done in ticks.items() if done is True}
        except ValueError:
            return self.reply(400, b"{}")
        PROGRESS.write_text(json.dumps(ticks, indent=2, sort_keys=True) + "\n")
        self.reply(200, b"{}")

    def reply(self, status, body):
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *args):
        pass


if __name__ == "__main__":
    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler)
    url = f"http://127.0.0.1:{PORT}"
    print(f"yked tutorial: {url}  (Ctrl+C stops it)")
    threading.Timer(0.3, webbrowser.open, [url]).start()
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
