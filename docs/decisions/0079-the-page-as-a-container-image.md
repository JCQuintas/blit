# 0079: Blitfin's page as a container image

Status: accepted (2026-12-26); made and tried on one machine, not yet sent anywhere: the
first goes out with the next release. The owner asked "how can I (and a user) run
blit/blitfin in a browser? Should we provide a readybuilt image for them?", then "do we
have a docker image we can release now?", and to the plan put to them: "yes, we can go
ahead", with "is there an optiuon without nginx? does it even make sense to use a nginx
image?".

## What there was

A release has `Blitfin-<version>-web.tar.gz` (0061): the page as files, for a web server
somebody already has. Whoever has none, and runs what they run at home in containers as
most who run Jellyfin do, had nothing to start.

## Decided

- **An image of Blitfin's page**: the files `web/build.sh` makes, and nginx to hand them
  out (`tools/package/web/Dockerfile`, `nginx.conf` beside it). `podman run -p 8080:80
  ghcr.io/jcquintas/blitfin` and the page is at `http://localhost:8080/`. Blit has none: it
  is no page.
- **Nothing is built in the image.** The page is built once, by the release's `web` job,
  and the image is those files copied onto nginx's. A page is the same for every
  processor, so the image is made for amd64 and arm64 on one machine with nothing run
  for the other, and it cannot differ from the `.tar.gz` of the same release.
- **nginx, and why something of its size at all.** The owner asked. What stands in the
  image has three things to do besides handing out six files, and all three were found
  by asking what goes wrong without them:
  - Say `Cache-Control: no-cache`. The files keep their names from one version to the
    next (`blitfin_bg.wasm`, `blitfin.js`). A browser left to guess how long to keep them
    goes on with the program it kept beside a newer page after the image is replaced.
    Told to ask each time, it is answered "not changed" until it is not.
  - Send the program packed: 14 MB of WebAssembly is 4.4 MB gzipped (`docs/web.md`). Also
    to a proxy that asks in its own name or as HTTP/1.0, which is what stands in front
    for `https` (`gzip_proxied any`, `gzip_http_version 1.0`).
  - Call `.wasm` `application/wasm`, or a browser does not start it as it arrives.
- **What else was looked at.**
  - *BusyBox's own `httpd`*, the smallest official image there is (a few MB). It can be
    told what `.wasm` is and can send a file packed beforehand, but what it is told
    (`httpd.conf`) has no line for a header to send: no `Cache-Control`, so the first
    point fails. Not taken for that. Read from what is known of it, not tried.
  - *Caddy*: does all three in a few lines and gets a certificate by itself, which
    nothing here asks of it: whoever has `https` has a proxy for it already. Bigger.
  - *A file server in one program on an empty image* (static-web-server and its like):
    as small as BusyBox and able, but somebody's own image or a program to build and
    keep up here. nginx is an official image, made for every processor, mended by
    others, and what whoever looks into the container expects to find.
  - *A server written here*: one more thing to keep safe, for six files.
  The base is `nginx:alpine-slim`, 20 MB unpacked: small beside the page it carries, and
  it is replaced by a newer one at every release, the image being made anew then.
- **Sent by the release** (`.github/workflows/release.yml`, the job `image`): to
  `ghcr.io/<owner>/blitfin`, under the version and under `latest`, with the repository
  and the commit written on it. After the release is made and with nothing waiting for
  it, so that failing leaves the release whole. With Docker's tools as the runner has
  them and no action from anybody: the job holds a token that may write packages.
- **The page has a folder of its own in the image** (`/srv/blitfin`), not nginx's, where
  nginx's own pages lie.

## What the owner has to do, once

GitHub makes a package private when it is first sent, whatever the repository is
(its documentation, "Configuring a package's access control and visibility"). After the
first release with an image: the package `blitfin` under the account's packages, "Package
settings", "Change visibility", "Public". It cannot be made private again afterwards.
Until then `podman pull` of it is refused to everybody else.

## Not done

- **`https` in the image.** The page from `http://` reaches a Jellyfin server on `http://`
  only (`docs/web.md`): at home that is the usual case. Behind `https` the page goes
  behind the same proxy the server is behind.
- **nginx not as root.** The official image starts as root and hands out as its own
  user, as it does everywhere it runs. Another image of nginx's does without root; that
  is another base to follow, for files anybody may read.
- **Docker Hub.** One place, the one the repository is at.
- **The image made on a pull request**, to try the job before a release needs it. The
  `Dockerfile` is two copies; the job was read by `actionlint` and has not run.

## How it was checked

- Made with podman 5.8 from the page as built for trying (not optimized: 121 MB of
  program), started, and asked: `.wasm` is `application/wasm`; packed when asked for so
  (18 MB sent for the 121), also with `Via` and as HTTP/1.0; `Cache-Control: no-cache` on
  everything; asked again with the tag it gave, "not changed" (304); what is not there,
  404; nginx's own `50x.html` not there. The image holds the page's six files.
- A browser without a window, the page from the container and the test server beside
  it: signed in, an episode played, nothing on the console.
- `actionlint` on the workflow.
- **Not tried**: the job itself, which runs when a release is made; the image for arm64;
  the image with the page as a release builds it; pulling from ghcr.io.
