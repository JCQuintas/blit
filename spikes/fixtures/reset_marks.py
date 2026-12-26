#!/usr/bin/env python3
"""Put the disposable spike server's marks back to how jellyfin_setup.py leaves them.

Runs that play (web/smoke.mjs, web/look.mjs, scripted runs) leave items watched or part
watched, and the subtitles an item was last played with, which the server goes back to.
The live tests begin from none of that. Reads spikes/fixtures/server.json.
"""
import json
import pathlib
import urllib.parse
import urllib.request

kept = json.loads((pathlib.Path(__file__).parent / "server.json").read_text())
BASE, TOKEN, USER = kept["base_url"], kept["token"], kept["user_id"]
AUTH = f'MediaBrowser Client="blitfin-spike", Device="spike", DeviceId="blitfin-spike", Version="0.0.0", Token="{TOKEN}"'


def call(method, path, query=None, body=None):
    url = BASE + path + ("?" + urllib.parse.urlencode(query) if query else "")
    headers = {"Authorization": AUTH}
    data = None
    if body is not None:
        data = json.dumps(body).encode()
        headers["Content-Type"] = "application/json"
    req = urllib.request.Request(url, data=data, method=method, headers=headers)
    with urllib.request.urlopen(req, timeout=60) as resp:
        raw = resp.read()
    return json.loads(raw) if raw else None


items = call("GET", "/Items", {"userId": USER, "recursive": "true", "enableUserData": "true",
                               "includeItemTypes": "Movie,Episode,Series,Season"})["Items"]
for item in items:
    data = item["UserData"]
    if item["Type"] == "Episode":
        # Played for a moment with no subtitles on: marking it unwatched does not make the
        # server forget the ones it was last played with. It is from a report of progress
        # that the server keeps them, so one stands between the start and the stop.
        said = {"ItemId": item["Id"], "MediaSourceId": item["Id"], "AudioStreamIndex": 1,
                "SubtitleStreamIndex": -1, "PositionTicks": 0, "PlayMethod": "DirectPlay",
                "PlaySessionId": "reset-marks"}
        call("POST", "/Sessions/Playing", body=said)
        call("POST", "/Sessions/Playing/Progress", body=said)
        call("POST", "/Sessions/Playing/Stopped", body=said)
    if item["Type"] == "Episode" or data.get("Played") or data.get("PlaybackPositionTicks"):
        call("DELETE", f"/UserPlayedItems/{item['Id']}", {"userId": USER})
    if data.get("IsFavorite"):
        call("DELETE", f"/UserFavoriteItems/{item['Id']}", {"userId": USER})
print(f"reset: {len(items)} items looked at")
