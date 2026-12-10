#!/usr/bin/env python3
"""Answers as Jellyfin servers answer whoever asks the local network for servers, so that
Blitfin's finding of them can be tried on one machine. It listens on this machine only.

    python3 spikes/fixtures/discovery_answer.py 7359 60 "Test server=http://127.0.0.1:8096" &
    BLITFIN_DISCOVER=127.0.0.1:7359 cargo run -p blitfin

usage: discovery_answer.py <port> <seconds to stay> <name>=<address> [<name>=<address> ...]
"""
import json
import socket
import sys
import time

port, seconds, servers = int(sys.argv[1]), float(sys.argv[2]), sys.argv[3:]
listening = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
listening.bind(("127.0.0.1", port))
until = time.monotonic() + seconds
while (left := until - time.monotonic()) > 0:
    listening.settimeout(left)
    try:
        question, asker = listening.recvfrom(256)
    except socket.timeout:
        break
    # A server answers this whatever the case of its letters.
    if b"who is jellyfinserver?" not in question.lower():
        continue
    for number, server in enumerate(servers):
        name, address = server.split("=", 1)
        answer = {
            "Address": address,
            "Id": f"fixture-{number}",
            "Name": name,
            "EndpointAddress": None,
        }
        listening.sendto(json.dumps(answer).encode(), asker)
