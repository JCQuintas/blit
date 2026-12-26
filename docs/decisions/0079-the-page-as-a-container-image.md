# 0079: Blitfin's page as a container image

Status: accepted (2026-12-26); first sent with 0.2.0 the same day, and there for anybody
to pull. The owner asked "how can I (and a user) run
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

## Who may pull it

GitHub's documentation has a package private when it is first sent, whatever the
repository is ("Configuring a package's access control and visibility"), to be made
public by its owner, once, in the package's settings. After 0.2.0 it was asked for by
nobody in particular, with no sign-in, and given: it is public. Whether GitHub made it
so or the owner did was not found out: the token this was looked at with may not read a
package's settings. Should a later one be refused: the package `blitfin` under the
account's packages, "Package settings", "Change visibility".

## Not done

- **`https` in the image.** The page from `http://` reaches a Jellyfin server on `http://`
  only (`docs/web.md`): at home that is the usual case. Behind `https` the page goes
  behind the same proxy the server is behind.
- **nginx not as root.** The official image starts as root and hands out as its own
  user, as it does everywhere it runs. Another image of nginx's does without root; that
  is another base to follow, for files anybody may read.
- **Docker Hub.** One place, the one the repository is at.
- **The image made on a pull request**, to try the job before a release needs it. The
  `Dockerfile` is two copies; the job ran first for 0.2.0, and held.

## How it was checked

- Made with podman 5.8 from the page as built for trying (not optimized: 121 MB of
  program), started, and asked: `.wasm` is `application/wasm`; packed when asked for so
  (18 MB sent for the 121), also with `Via` and as HTTP/1.0; `Cache-Control: no-cache` on
  everything; asked again with the tag it gave, "not changed" (304); what is not there,
  404; nginx's own `50x.html` not there. The image holds the page's six files.
- A browser without a window, the page from the container and the test server beside
  it: signed in, an episode played, nothing on the console.
- `actionlint` on the workflow.
- With 0.2.0 (2026-12-26): the job `image` green at its first run, after `publish`.
  `ghcr.io/jcquintas/blitfin` answers for `0.2.0` and for `latest` without a sign-in,
  with an image for amd64 (13.7 MB to pull) and one for arm64 (14.3 MB), 5.4 MB of each
  the page.
- **Not tried**: the image as sent, pulled and run; either processor's, then.
