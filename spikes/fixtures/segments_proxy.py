#!/usr/bin/env python3
"""Stands before a Jellyfin server and answers for it what it knows of an item's intro, its
credits and the like, which a server only knows through a plugin that finds them. All else
goes to the server and comes back untouched. So Blitfin's offer to skip them can be tried
against the disposable server, which has no such plugin. Every item gets the same stretches.

It listens on this machine only and says nothing of what passes through. It does not carry
the socket a client keeps open for news and commands: a client goes without.

    python3 spikes/fixtures/segments_proxy.py 18097 600 http://127.0.0.1:8096 Intro:2-8 Outro:15-20 &
    cargo run -p blitfin -- --server http://127.0.0.1:18097 --user <name>

usage: segments_proxy.py <port> <seconds to stay> <server> <kind>:<from>-<to> [...]
(kinds as the server names them: Intro, Outro, Recap, Preview, Commercial; times in seconds)
"""
import http.client
import http.server
import json
import sys
import threading
import urllib.parse
import uuid

port, seconds, server = int(sys.argv[1]), float(sys.argv[2]), urllib.parse.urlsplit(sys.argv[3])
TICKS = 10_000_000
stretches = []
for stretch in sys.argv[4:]:
    kind, times = stretch.split(":", 1)
    start, end = (float(time) for time in times.split("-", 1))
    stretches.append((kind, int(start * TICKS), int(end * TICKS)))
# Not passed on in either direction: they are about one connection, not about what is sent.
HOP = {"connection", "keep-alive", "transfer-encoding", "upgrade", "host", "proxy-connection"}


class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self, *_):
        # Addresses and headers can carry an access token.
        pass

    def segments(self, item):
        body = json.dumps({
            "Items": [
                {"Id": str(uuid.uuid4()), "ItemId": item, "Type": kind, "StartTicks": start, "EndTicks": end}
                for kind, start, end in stretches
            ],
            "TotalRecordCount": len(stretches),
            "StartIndex": 0,
        }).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def pass_on(self):
        path = urllib.parse.urlsplit(self.path).path
        if self.command == "GET" and path.lower().startswith("/mediasegments/"):
            return self.segments(path.rsplit("/", 1)[1])
        if self.headers.get("Upgrade"):
            return self.send_error(404)
        length = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(length) if length else None
        headers = {name: value for name, value in self.headers.items() if name.lower() not in HOP}
        asking = http.client.HTTPConnection(server.hostname, server.port or 80, timeout=60)
        try:
            asking.request(self.command, self.path, body=body, headers=headers)
            answer = asking.getresponse()
            self.send_response(answer.status)
            for name, value in answer.getheaders():
                if name.lower() not in HOP:
                    self.send_header(name, value)
            self.end_headers()
            # Without a length the end of the connection is the end of it, which is what
            # the version of the protocol spoken here (1.0) says.
            while chunk := answer.read(65536):
                self.wfile.write(chunk)
        except (BrokenPipeError, ConnectionResetError):
            # Whoever asked went away, as a player does when it seeks.
            pass
        finally:
            asking.close()

    do_GET = do_POST = do_DELETE = do_HEAD = do_PUT = pass_on


listening = http.server.ThreadingHTTPServer(("127.0.0.1", port), Handler)
threading.Timer(seconds, listening.shutdown).start()
listening.serve_forever()
