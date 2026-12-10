#!/usr/bin/env python3
"""Configure the disposable spike Jellyfin server and write spikes/fixtures/server.json.

Container (start it first):
  docker run -d --name blitfin-spike-jellyfin -p 127.0.0.1:8096:8096 \
    -v "$PWD/spikes/fixtures/jellyfin-config:/config" -v "$PWD/spikes/fixtures/jellyfin-cache:/cache" \
    -v "$PWD/spikes/fixtures/media:/media:ro" docker.io/jellyfin/jellyfin:latest

Every endpoint/field used here was checked against the server's own /api-docs/openapi.json
(Jellyfin 12.4.0). Idempotent: skips the wizard when it is already completed.
Throwaway credentials on a localhost-only server; never reuse this for a real one.
"""
import json
import pathlib
import time
import urllib.parse
import urllib.request

BASE = "http://127.0.0.1:8096"
AUTH = 'MediaBrowser Client="blitfin-spike", Device="spike", DeviceId="blitfin-spike", Version="0.0.0"'
USER, PW = "spike", "spike"
# A second user, to try what several users of one installation see.
GUEST, GUEST_PW = "guest", "guest-69e92ddc"


def call(method, path, body=None, token=None, query=None):
    url = BASE + path + ("?" + urllib.parse.urlencode(query) if query else "")
    headers = {"Authorization": AUTH + (f', Token="{token}"' if token else "")}
    data = None
    if body is not None:
        data = json.dumps(body).encode()
        headers["Content-Type"] = "application/json"
    req = urllib.request.Request(url, data=data, method=method, headers=headers)
    with urllib.request.urlopen(req, timeout=60) as resp:
        raw = resp.read()
    return json.loads(raw) if raw else None


info = call("GET", "/System/Info/Public")
if not info["StartupWizardCompleted"]:
    call("POST", "/Startup/Configuration",
         {"UICulture": "en-US", "MetadataCountryCode": "US", "PreferredMetadataLanguage": "en"})
    call("GET", "/Startup/User")  # creates the initial user that the POST below renames
    call("POST", "/Startup/User", {"Name": USER, "Password": PW})
    # No internet metadata/image fetchers: synthetic clips, keep the scan fast and offline.
    call("POST", "/Library/VirtualFolders",
         {"LibraryOptions": {
             "Enabled": True,
             "PathInfos": [{"Path": "/media/Movies"}],
             "EnableInternetProviders": False,
             "TypeOptions": [{"Type": "Movie", "MetadataFetchers": [], "ImageFetchers": []}],
         }},
         query={"name": "Movies", "collectionType": "movies", "refreshLibrary": "true"})
    call("POST", "/Startup/RemoteAccess", {"EnableRemoteAccess": True})
    call("POST", "/Startup/Complete")

auth = call("POST", "/Users/AuthenticateByName", {"Username": USER, "Pw": PW})
token, user_id = auth["AccessToken"], auth["User"]["Id"]
if not any(user["Name"] == GUEST for user in call("GET", "/Users", token=token)):
    call("POST", "/Users/New", {"Name": GUEST, "Password": GUEST_PW}, token=token)
# The show of make-media.sh has a library of its own, added to servers set up before it existed.
if not any(folder["Name"] == "Shows" for folder in call("GET", "/Library/VirtualFolders", token=token)):
    call("POST", "/Library/VirtualFolders",
         {"LibraryOptions": {
             "Enabled": True,
             "PathInfos": [{"Path": "/media/Shows"}],
             "EnableInternetProviders": False,
             "TypeOptions": [{"Type": kind, "MetadataFetchers": [], "ImageFetchers": []}
                             for kind in ("Series", "Season", "Episode")],
         }},
         token=token, query={"name": "Shows", "collectionType": "tvshows", "refreshLibrary": "true"})
# And so do the many small movies of make-media.sh, apart from the three that tests count.
if not any(folder["Name"] == "Stacks" for folder in call("GET", "/Library/VirtualFolders", token=token)):
    call("POST", "/Library/VirtualFolders",
         {"LibraryOptions": {
             "Enabled": True,
             "PathInfos": [{"Path": "/media/Stacks"}],
             "EnableInternetProviders": False,
             "TypeOptions": [{"Type": "Movie", "MetadataFetchers": [], "ImageFetchers": []}],
         }},
         token=token, query={"name": "Stacks", "collectionType": "movies", "refreshLibrary": "true"})
# Picks up media added after the first run (POST /Library/Refresh in the spec).
call("POST", "/Library/Refresh", token=token)
libraries = {folder["Name"]: folder["ItemId"] for folder in call("GET", "/Library/VirtualFolders", token=token)}
stacks = sum(1 for movie in pathlib.Path(__file__).with_name("media").joinpath("Stacks").iterdir() if movie.is_dir())

items = []
for _ in range(240):  # library scan is async
    res = call("GET", "/Items", token=token,
               query={"userId": user_id, "parentId": libraries["Movies"], "recursive": "true",
                      "includeItemTypes": "Movie", "fields": "MediaSources"})
    items = res["Items"]
    stacked = call("GET", "/Items", token=token,
                   query={"userId": user_id, "parentId": libraries["Stacks"], "recursive": "true",
                          "includeItemTypes": "Movie"})["Items"]
    # The three clips of make-media.sh, each with the poster and the backdrop next to it.
    episodes = call("GET", "/Items", token=token,
                    query={"userId": user_id, "recursive": "true", "includeItemTypes": "Episode",
                           "fields": "MediaSources"})["Items"]
    # And what the files next to them say about them (make-media.sh, "about").
    if (len(items) >= 3 and all(i["ImageTags"].get("Primary") and i["BackdropImageTags"] for i in items)
            and all(i.get("CommunityRating") and i.get("PremiereDate") for i in items)
            # And the long clip's subtitles, which are files of their own.
            and any(stream.get("IsExternal") for i in items if "Long" in i["Name"]
                    for stream in (i.get("MediaSources") or [{}])[0].get("MediaStreams") or [])
            and len(episodes) >= 4 and all(e["ImageTags"].get("Primary") for e in episodes)
            # And the second season's two audio tracks, which came later than its episodes.
            and all(sum(stream["Type"] == "Audio" for stream in e["MediaSources"][0]["MediaStreams"]) == 2
                    for e in episodes if e.get("ParentIndexNumber") == 2)
            # And every one of the stacks, with its poster and what its file says of it.
            and len(stacked) >= stacks
            and all(i["ImageTags"].get("Primary") and i.get("ProductionYear") for i in stacked)):
        break
    time.sleep(2)

# Small pictures of moments of each video, for a seek bar ("trickplay"): a library has to ask
# for them, and a task of the server's makes them (UpdateLibraryOptions and StartTask in the
# spec). Some 30 s for everything the first time, nothing to do after that. Not for the
# stacks: two seconds have nothing to show, and nothing plays them for long.
pictured = [name for name in libraries if name != "Stacks"]
for folder in call("GET", "/Library/VirtualFolders", token=token):
    options = folder["LibraryOptions"]
    if folder["Name"] in pictured and not options.get("EnableTrickplayImageExtraction"):
        options["EnableTrickplayImageExtraction"] = True
        call("POST", "/Library/VirtualFolders/LibraryOptions",
             {"Id": folder["ItemId"], "LibraryOptions": options}, token=token)
task = next(t for t in call("GET", "/ScheduledTasks", token=token) if t["Key"] == "RefreshTrickplayImages")
call("POST", "/ScheduledTasks/Running/" + task["Id"], token=token)
for _ in range(120):
    videos = [video for name in pictured
              for video in call("GET", "/Items", token=token,
                                query={"userId": user_id, "parentId": libraries[name], "recursive": "true",
                                       "includeItemTypes": "Movie,Episode", "fields": "Trickplay"})["Items"]]
    if videos and all(video.get("Trickplay") for video in videos):
        break
    time.sleep(2)

# A playlist and a collection, for a client to look into and to play (CreatePlaylist and
# CreateCollection in the spec). The playlist is not in the order of its names, starts with
# something short, and has an episode among the movies; the collection is two of the movies.
by_name = {i["Name"]: i["Id"] for i in items + episodes}


def named(part):
    return next(found for name, found in by_name.items() if part in name)


made = {i["Name"] for i in call("GET", "/Items", token=token,
                                query={"userId": user_id, "recursive": "true",
                                       "includeItemTypes": "Playlist,BoxSet"})["Items"]}
if "Spike Mix" not in made:
    call("POST", "/Playlists", {"Name": "Spike Mix", "UserId": user_id, "MediaType": "Video",
                                "Ids": [named("S01E02"), named("Long"), named("4K")]}, token=token)
if "Spike Pair" not in made:
    call("POST", "/Collections", token=token,
         query={"name": "Spike Pair", "ids": ",".join([named("4K"), named("1080p")])})

out = {
    "base_url": BASE,
    "server_version": info["Version"],
    "user_id": user_id,
    "token": token,
    "items": [{"id": i["Id"], "name": i["Name"],
               "container": (i.get("MediaSources") or [{}])[0].get("Container")} for i in items],
}
path = pathlib.Path(__file__).with_name("server.json")
path.write_text(json.dumps(out, indent=2) + "\n")
print(json.dumps({**out, "token": "<redacted>"}, indent=2))
