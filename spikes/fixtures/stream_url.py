#!/usr/bin/env python3
"""Print direct-play URL (and optionally the auth header) for a fixture item.

usage: stream_url.py [hdr|sdr] [--header]
URL has no token: pass the Authorization header to the player instead.
"""
import json
import pathlib
import sys

s = json.loads(pathlib.Path(__file__).with_name("server.json").read_text())
if "--header" in sys.argv:
    print(f'Authorization: MediaBrowser Token="{s["token"]}"')
else:
    want = "1080p" if "sdr" in sys.argv else "4K"
    item = next(i for i in s["items"] if want in i["name"])
    # GET /Videos/{itemId}/stream?static=true&mediaSourceId= (params verified in the 12.4.0 spec)
    print(f'{s["base_url"]}/Videos/{item["id"]}/stream?static=true&mediaSourceId={item["id"]}')
