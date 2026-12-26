# Blitfin as a page (docs/web.md) with something to hand it out (docs/decisions/0079): the
# files `web/build.sh` makes, on nginx. Nothing is built in here, so the image is the same
# for every processor the nginx one is made for.
#
#   web/build.sh
#   podman build -f tools/package/web/Dockerfile -t blitfin .      (or docker)
#   podman run --rm -p 8080:80 blitfin                             then http://localhost:8080/
#
# From the repository's root: `.dockerignore` there sends the builder those files and
# nginx.conf, and nothing else.
FROM docker.io/library/nginx:alpine-slim
LABEL org.opencontainers.image.title="Blitfin" \
      org.opencontainers.image.description="Blitfin, a Jellyfin client, as a page for a browser" \
      org.opencontainers.image.source="https://github.com/JCQuintas/blit" \
      org.opencontainers.image.licenses="GPL-3.0-or-later"
COPY tools/package/web/nginx.conf /etc/nginx/conf.d/default.conf
COPY target/web /srv/blitfin
