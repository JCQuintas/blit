#!/usr/bin/env python3
"""Ask the fixture server for an HLS transcode of an item and print the playlist URL.

usage: hls_url.py [hdr|sdr]

Jellyfin 12.4.0's OpenAPI spec documents no HLS routes, so the only spec-backed way to get one is
POST /Items/{itemId}/PlaybackInfo with a DeviceProfile that has no DirectPlayProfiles and an `hls`
TranscodingProfile, then use MediaSources[].TranscodingUrl as an opaque, server-relative URL.
(DeviceProfile / TranscodingProfile / MediaSourceInfo field names verified in that spec.)
"""
import json
import pathlib
import sys
import urllib.request

s = json.loads(pathlib.Path(__file__).with_name("server.json").read_text())
want = "4K" if "hdr" in sys.argv else "1080p"
item = next(i for i in s["items"] if want in i["name"])

profile = {
    "MaxStreamingBitrate": 8_000_000,
    "DirectPlayProfiles": [],
    "TranscodingProfiles": [{
        "Container": "mp4", "Type": "Video", "VideoCodec": "h264", "AudioCodec": "aac",
        "Protocol": "hls", "Context": "Streaming", "MinSegments": 1, "BreakOnNonKeyFrames": True,
    }],
    "ContainerProfiles": [], "CodecProfiles": [], "SubtitleProfiles": [],
}
req = urllib.request.Request(
    f'{s["base_url"]}/Items/{item["id"]}/PlaybackInfo',
    data=json.dumps({"UserId": s["user_id"], "DeviceProfile": profile,
                     "EnableDirectPlay": False, "EnableDirectStream": False}).encode(),
    method="POST",
    headers={"Content-Type": "application/json",
             "Authorization": 'MediaBrowser Client="blitfin-spike", Device="spike", '
                              f'DeviceId="blitfin-spike", Version="0.0.0", Token="{s["token"]}"'})
with urllib.request.urlopen(req, timeout=60) as resp:
    info = json.load(resp)
src = info["MediaSources"][0]
if "--debug" in sys.argv:
    print(json.dumps({k: src.get(k) for k in ("SupportsDirectPlay", "SupportsDirectStream",
          "SupportsTranscoding", "TranscodingSubProtocol", "TranscodingContainer")}), file=sys.stderr)
print(s["base_url"] + src["TranscodingUrl"])
