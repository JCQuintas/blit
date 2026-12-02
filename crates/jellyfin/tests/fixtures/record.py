#!/usr/bin/env python3
"""Records the JSON fixtures in this directory from a disposable Jellyfin server.

usage: record.py [base_url]     default: http://127.0.0.1:8096

Expects the throwaway server from spikes/fixtures (user "spike", password "spike", two synthetic
movies). The access token is replaced with "test-token" everywhere before anything is written.
Every endpoint and field used here is in spec/jellyfin-12.4.0.json.
"""
import json
import pathlib
import sys
import urllib.parse
import urllib.request

BASE = sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:8096"
HERE = pathlib.Path(__file__).parent
IDENTITY = 'MediaBrowser Client="Blitfin", Device="fixture-recorder", DeviceId="fixture-recorder", Version="0.1.0"'
token = None


def call(method, path, body=None, query=None):
    url = BASE + path + ("?" + urllib.parse.urlencode(query, doseq=True) if query else "")
    headers = {"Authorization": IDENTITY + (f', Token="{token}"' if token else "")}
    data = None
    if body is not None:
        data = json.dumps(body).encode()
        headers["Content-Type"] = "application/json"
    request = urllib.request.Request(url, data=data, method=method, headers=headers)
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)


def save(name, value):
    text = json.dumps(value, indent=1, ensure_ascii=False)
    if token:
        text = text.replace(token, "test-token")
    (HERE / f"{name}.json").write_text(text + "\n")
    print("wrote", name)


save("system_info_public", call("GET", "/System/Info/Public"))
auth = call("POST", "/Users/AuthenticateByName", {"Username": "spike", "Pw": "spike"})
token, user_id = auth["AccessToken"], auth["User"]["Id"]
save("authenticate_by_name", auth)
save("users_me", call("GET", "/Users/Me"))
save("user_views", call("GET", "/UserViews", query={"userId": user_id}))
movies = call("GET", "/Items", query={
    "userId": user_id, "recursive": "true", "includeItemTypes": ["Movie"], "sortBy": ["SortName"],
    "sortOrder": ["Ascending"], "fields": ["Overview"], "startIndex": 0, "limit": 50,
})
save("items_movies", movies)
save("utc_time", call("GET", "/GetUtcTime"))

# Playback negotiation for the 1080p H.264 clip: once with a profile that can play it as is, once
# with a profile that can play nothing directly, which makes the server offer an HLS transcode.
clip = next(item for item in movies["Items"] if "1080p" in item["Name"])
transcoding = [{
    "Container": "mp4", "Type": "Video", "VideoCodec": "h264", "AudioCodec": "aac",
    "Protocol": "hls", "Context": "Streaming", "MinSegments": 1, "BreakOnNonKeyFrames": True,
}]
profiles = {
    "playback_info_direct": [{"Container": "mp4,mkv", "Type": "Video", "VideoCodec": "h264,hevc", "AudioCodec": "aac"}],
    "playback_info_transcode": [],
}
for name, direct_play in profiles.items():
    save(name, call("POST", f"/Items/{clip['Id']}/PlaybackInfo", {
        "UserId": user_id,
        "MaxStreamingBitrate": 8_000_000,
        "DeviceProfile": {
            "MaxStreamingBitrate": 8_000_000,
            "DirectPlayProfiles": direct_play,
            "TranscodingProfiles": transcoding,
            "ContainerProfiles": [], "CodecProfiles": [], "SubtitleProfiles": [],
        },
    }))
