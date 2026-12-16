#!/bin/sh
# Makes a Flatpak of Blit or of Blitfin (docs/decisions/0056): builds it with flatpak-builder
# from the manifest in tools/package/flatpak, and writes it as one file to install,
# target/package/<Name>-<version>-<processor>.flatpak.
#
# usage: tools/package/flatpak.sh blit|blitfin
#
# Needs flatpak, flatpak-builder, and Flathub among this user's remotes, from which the
# runtime and its SDK are installed:
#   flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
# What is built on the way stays under target/flatpak, to go on from the next time.
# FLATPAK_BUILDER_ARGS has more to tell flatpak-builder.
set -eu
case "${1:-}" in
blit) name=Blit ;;
blitfin) name=Blitfin ;;
*)
    echo "usage: $0 blit|blitfin" >&2
    exit 2
    ;;
esac
cd "$(dirname "$0")/../.."
id="dev.jcquintas.$1"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
out="target/package/$name-$version-$(uname -m).flatpak"
mkdir -p target/package target/flatpak
# Without rofiles-fuse: a container has no FUSE to give, and nothing here needs it.
# shellcheck disable=SC2086
flatpak-builder --user --install-deps-from=flathub --force-clean --disable-rofiles-fuse \
    --state-dir=target/flatpak/state --repo=target/flatpak/repo ${FLATPAK_BUILDER_ARGS:-} \
    "target/flatpak/$1" "tools/package/flatpak/$id.yml"
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
    target/flatpak/repo "$out" "$id"
echo "$out"
echo "to install: flatpak install --user $out"
