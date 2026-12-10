#!/usr/bin/env python3
"""Records the JSON fixtures in this directory from a disposable Jellyfin server.

usage: record.py [base_url]     default: http://127.0.0.1:8096

Expects the throwaway server from spikes/fixtures (user "spike", password "spike", three synthetic
movies and a show of two seasons). The access token is replaced with "test-token" everywhere before anything is written.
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
        raw = response.read()
    return json.loads(raw) if raw else None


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
user_views = call("GET", "/UserViews", query={"userId": user_id})
save("user_views", user_views)
# The libraries by name. "Stacks" holds 120 small movies for grids to scroll; only what says so
# looks in there.
libraries = {view["Name"]: view["Id"] for view in user_views["Items"]}
# Whatever was played on this server by hand is forgotten first, so that the recordings do not
# depend on it (DELETE /UserPlayedItems/{itemId}, MarkUnplayedItem in the spec).
playable = {"Items": [
    item for library in ("Movies", "Shows")
    for item in call("GET", "/Items", query={
        "userId": user_id, "parentId": libraries[library], "recursive": "true",
        "includeItemTypes": ["Movie", "Episode"],
    })["Items"]
]}
for item in playable["Items"]:
    call("DELETE", f"/UserPlayedItems/{item['Id']}", query={"userId": user_id})
# The same for the audio and subtitle streams it remembers of each from a client's reports.
# Only a report of progress clears them, and only while the user has remembering switched off
# (POST /Users/Configuration, UpdateUserConfiguration in the spec).
settings = call("GET", "/Users/Me")["Configuration"]
call("POST", "/Users/Configuration", {**settings, "RememberAudioSelections": False, "RememberSubtitleSelections": False},
     query={"userId": user_id})
try:
    for item in playable["Items"]:
        for report in ("/Sessions/Playing", "/Sessions/Playing/Progress", "/Sessions/Playing/Stopped"):
            call("POST", report, {"ItemId": item["Id"], "MediaSourceId": item["Id"], "PositionTicks": 0})
        call("DELETE", f"/UserPlayedItems/{item['Id']}", query={"userId": user_id})
finally:
    call("POST", "/Users/Configuration", settings, query={"userId": user_id})
# Leave a place to resume from in the long clip, 90 s in, so the recording shows what the server
# sends for a half-watched item. (It only keeps one for items of five minutes or more.)
long_clip = call("GET", "/Items", query={"userId": user_id, "recursive": "true", "searchTerm": "Long"})["Items"][0]
for report, ticks in (("/Sessions/Playing", 0), ("/Sessions/Playing/Stopped", 90 * 10_000_000)):
    call("POST", report, {"ItemId": long_clip["Id"], "MediaSourceId": long_clip["Id"], "PositionTicks": ticks})

movies = call("GET", "/Items", query={
    "userId": user_id, "parentId": libraries["Movies"], "recursive": "true",
    "includeItemTypes": ["Movie"], "sortBy": ["SortName"],
    "sortOrder": ["Ascending"], "fields": ["Overview"], "startIndex": 0, "limit": 50,
})
save("items_movies", movies)
# What the movies can be narrowed down by: the genres and the years among them.
save("filters_movies", call("GET", "/Items/Filters",
                            query={"userId": user_id, "parentId": libraries["Movies"]}))


def children(parent):
    """What the client asks for when a folder is opened."""
    return call("GET", "/Items", query={
        "userId": user_id, "recursive": "false", "parentId": parent, "sortBy": ["SortName"],
        "sortOrder": ["Ascending"], "fields": ["Overview"], "startIndex": 0, "limit": 100,
        "enableTotalRecordCount": "true",
    })


# From the top down to the episodes of the show's first season.
top = call("GET", "/Items", query={
    "userId": user_id, "recursive": "false", "sortBy": ["SortName"], "sortOrder": ["Ascending"],
    "fields": ["Overview"], "startIndex": 0, "limit": 100, "enableTotalRecordCount": "true",
})
save("items_top", top)
shows = next(item for item in top["Items"] if item["Name"] == "Shows")
seasons = children(children(shows["Id"])["Items"][0]["Id"])
save("items_seasons", seasons)
episodes = children(seasons["Items"][0]["Id"])
save("items_episodes", episodes)

# A home screen's two lists. The long clip is in the middle already; watching the show's first
# episode makes its second the one that comes next.
call("POST", f"/UserPlayedItems/{episodes['Items'][0]['Id']}", query={"userId": user_id})
save("resume_items", call("GET", "/UserItems/Resume", query={"userId": user_id, "mediaTypes": ["Video"], "limit": 12}))
save("next_up", call("GET", "/Shows/NextUp", query={"userId": user_id, "enableResumable": "false", "limit": 12}))
movies_library = next(item for item in top["Items"] if item["Name"] == "Movies")
save("latest_movies", call("GET", "/Items/Latest", query={"userId": user_id, "parentId": movies_library["Id"], "limit": 12}))
save("latest_shows", call("GET", "/Items/Latest", query={"userId": user_id, "parentId": shows["Id"], "limit": 12}))
# One movie in full, and what the server finds to be like it.
hdr = next(item for item in movies["Items"] if "4K" in item["Name"])
save("item_movie", call("GET", f"/Items/{hdr['Id']}", query={"userId": user_id}))
save("similar_movie", call("GET", f"/Items/{hdr['Id']}/Similar", query={"userId": user_id, "limit": 12}))
save("utc_time", call("GET", "/GetUtcTime"))

# Playback negotiation for the 1080p H.264 clip, with profiles shaped like the ones the client
# builds: once for a player that plays any file, once for one that plays no file as it is, which
# makes the server offer an HLS conversion.
clip = next(item for item in movies["Items"] if "1080p" in item["Name"])
converted = [{
    "Type": "Video", "Protocol": "hls", "Context": "Streaming",
    "Container": "ts", "VideoCodec": "h264", "AudioCodec": "aac",
}]
profiles = {
    "playback_info_direct": [{"Type": "Video"}],
    "playback_info_transcode": [],
}
for name, direct_play in profiles.items():
    save(name, call("POST", f"/Items/{clip['Id']}/PlaybackInfo", {
        "UserId": user_id,
        "MaxStreamingBitrate": 1_000_000_000,
        "DeviceProfile": {
            "MaxStreamingBitrate": 1_000_000_000,
            "DirectPlayProfiles": direct_play,
            "TranscodingProfiles": converted,
        },
    }))

# The long clip has subtitles in files of their own. A player that says it takes such files is
# told where each is.
long_clip = next(item for item in movies["Items"] if "Long" in item["Name"])
save("playback_info_subtitles", call("POST", f"/Items/{long_clip['Id']}/PlaybackInfo", {
    "UserId": user_id,
    "DeviceProfile": {
        "DirectPlayProfiles": [{"Type": "Video"}],
        "TranscodingProfiles": converted,
        "SubtitleProfiles": [{"Format": "srt", "Method": "External"}],
    },
}))

# The second season's episodes have two audio and two subtitle tracks inside the file. Which
# ones the server would have on depends on what the user set: here Portuguese audio rather
# than the file's default, and Portuguese subtitles always. The settings are put back after
# (POST /Users/Configuration, UpdateUserConfiguration in the spec).
settings = call("GET", "/Users/Me")["Configuration"]
second_season = children(seasons["Items"][1]["Id"])
call("POST", "/Users/Configuration", {
    **settings, "AudioLanguagePreference": "por", "PlayDefaultAudioTrack": False,
    "SubtitleMode": "Always", "SubtitleLanguagePreference": "por",
}, query={"userId": user_id})
try:
    save("playback_info_tracks", call("POST", f"/Items/{second_season['Items'][0]['Id']}/PlaybackInfo", {
        "UserId": user_id,
        "DeviceProfile": {
            "DirectPlayProfiles": [{"Type": "Video"}],
            "TranscodingProfiles": converted,
            "SubtitleProfiles": [{"Format": "subrip", "Method": "Embed"}],
        },
    }))
finally:
    call("POST", "/Users/Configuration", settings, query={"userId": user_id})
