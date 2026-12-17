#!/usr/bin/env python3
"""Makes Blit.app and Blitfin.app on macOS and a disk image of each, with libmpv and all it
loads inside.

Run from the repository root:

    python3 tools/package/macos.py [--sign <identity>] [--debug] [--only blit|blitfin]

What comes out is under target/package/. Without --sign the code is signed ad hoc: that runs
on the machine it was made on, and elsewhere only once the user has allowed it. Nothing is
notarized. --debug takes the debug build, which is there sooner.

The libraries are the ones this machine has (Homebrew's mpv and what it depends on), so the
result is for this machine's processor and for its version of macOS or a later one.
docs/decisions/0052 says what is still missing for something to hand out.
"""
import argparse
import json
import os
import pathlib
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile

INSIDE = "@executable_path/../Frameworks/"
# Each program's icon, drawn and as a picture of 1024 by 1024 (docs/decisions/0059).
ICONS = pathlib.Path("tools", "package", "icons")
SYSTEM = ("/usr/lib/", "/System/")


def run(*command, quiet=False):
    done = subprocess.run(command, capture_output=True, text=True)
    if done.returncode != 0:
        sys.exit("%s\n%s%s" % (" ".join(command), done.stdout, done.stderr))
    if not quiet and done.stderr.strip():
        print(done.stderr.strip(), file=sys.stderr)
    return done.stdout


def loads(path):
    """The names of the libraries a file says it loads, as it says them."""
    lines = run("otool", "-L", str(path)).splitlines()[1:]
    names = [line.split(" (")[0].strip() for line in lines]
    # A library names itself first.
    return [name for name in names if os.path.basename(name) != os.path.basename(path)]


def commands(path, wanted):
    """The values of `field` in every load command of kind `command`."""
    command, field = wanted
    lines = run("otool", "-l", str(path)).splitlines()
    found = []
    for index, line in enumerate(lines):
        if line.strip() == "cmd " + command:
            for later in lines[index + 1 : index + 6]:
                parts = later.split()
                if parts and parts[0] == field:
                    found.append(parts[1])
                    break
    return found


def where(name, user):
    """The file a name stands for, to the file that says it."""
    here = os.path.dirname(user)
    if name.startswith("@loader_path/"):
        return os.path.join(here, name[len("@loader_path/") :])
    if name.startswith("@rpath/"):
        for rpath in commands(user, ("LC_RPATH", "path")):
            found = os.path.join(rpath.replace("@loader_path", here), name[len("@rpath/") :])
            if os.path.exists(found):
                return found
        sys.exit("%s loads %s, which is nowhere its search paths say" % (user, name))
    return name


def gather(binary):
    """Every library outside the system that the program loads, directly or not: for each
    file, where it really is, and for each file that loads some, under which names."""
    files, names, todo = {}, {}, [str(binary)]
    while todo:
        user = todo.pop()
        names[user] = {}
        for name in loads(user):
            if name.startswith(SYSTEM):
                continue
            real = os.path.realpath(where(name, user))
            if not os.path.exists(real):
                sys.exit("%s loads %s, which is not there" % (user, name))
            names[user][name] = real
            if real not in files:
                files[real] = os.path.basename(real)
                todo.append(real)
    if len(set(files.values())) != len(files):
        sys.exit("two libraries of one name: %s" % sorted(files.values()))
    return files, names


def oldest_system(paths):
    """The oldest macOS that all of them run on."""
    versions = []
    for path in paths:
        found = commands(path, ("LC_BUILD_VERSION", "minos"))
        found += commands(path, ("LC_VERSION_MIN_MACOSX", "version"))
        versions += [tuple(int(part) for part in version.split(".")) for version in found]
    return ".".join(str(part) for part in max(versions))


def playable():
    """How the names of files end that Blit takes for something to play: its own list."""
    source = pathlib.Path("crates/blit/src/files.rs").read_text()
    listed = re.search(r"const PLAYABLE: &\[&str\] = &\[(.*?)\];", source, re.S)
    if not listed:
        sys.exit("crates/blit/src/files.rs no longer says which files can be played")
    return re.findall(r'"([a-z0-9]+)"', listed.group(1))


def blit_says():
    """What only Blit's Info.plist says: the kinds of file it opens, for the Finder to offer
    it for them. Never by itself the program a kind is opened with."""
    kind = {"CFBundleTypeRole": "Viewer", "LSHandlerRank": "Alternate"}
    return {
        "CFBundleDocumentTypes": [
            # What the system knows as film or sound.
            {
                **kind,
                "CFBundleTypeName": "Film or sound",
                "LSItemContentTypes": ["public.movie", "public.audio"],
            },
            # And what it has no kind for, such as Matroska, by how the name ends.
            {
                **kind,
                "CFBundleTypeName": "Film or sound, by its name",
                "CFBundleTypeExtensions": playable(),
            },
        ]
    }


def blitfin_says():
    """What only Blitfin's says. The system asks with it when the form looks for servers."""
    return {
        "NSLocalNetworkUsageDescription": "Blitfin looks for Jellyfin servers on your network."
    }


# The programs by their cargo package: the name, the identifier (Blitfin keeps its settings
# under its own, crates/blitfin/src/paths.rs), and what else Info.plist is to say.
APPS = {
    "blit": ("Blit", "dev.jcquintas.blit", blit_says),
    "blitfin": ("Blitfin", "dev.jcquintas.blitfin", blitfin_says),
}


def said_of(program, files):
    """A line for each library: what it is of, in which version, under which licence."""
    formulae = {}
    for real, name in files.items():
        match = re.search(r"/Cellar/([^/]+)/([^/]+)/", real)
        formulae.setdefault(match.groups() if match else (real, "?"), []).append(name)
    licences = {}
    known = subprocess.run(
        ["brew", "info", "--json=v2", *sorted({formula for formula, _ in formulae})],
        capture_output=True,
        text=True,
        env={**os.environ, "HOMEBREW_NO_AUTO_UPDATE": "1"},
    )
    if known.returncode == 0:
        for formula in json.loads(known.stdout)["formulae"]:
            licences[formula["name"]] = formula.get("license") or "not said"
    lines = [
        "%s is under the GNU General Public License, version 3 or later." % program,
        "It comes with these libraries, as Homebrew builds them (https://brew.sh),",
        "each under a licence of its own:",
        "",
    ]
    for (formula, version), names in sorted(formulae.items()):
        licence = licences.get(formula, "see the formula")
        lines.append("%s %s (%s): %s" % (formula, version, licence, ", ".join(sorted(names))))
    return "\n".join(lines) + "\n"


def icon(crate, resources):
    """Puts the program's icon there, in every size the system asks for one in."""
    with tempfile.TemporaryDirectory() as scratch:
        sizes = pathlib.Path(scratch, "icon.iconset")
        sizes.mkdir()
        for points in (16, 32, 128, 256, 512):
            for dots, mark in ((points, ""), (points * 2, "@2x")):
                name = "icon_%dx%d%s.png" % (points, points, mark)
                drawn = str(ICONS / (crate + ".png"))
                run("sips", "-z", str(dots), str(dots), drawn, "--out", str(sizes / name), quiet=True)
        run("iconutil", "-c", "icns", str(sizes), "-o", str(resources / (crate + ".icns")), quiet=True)


def package(crate, built, version, sign):
    """Makes the application of one program, from what cargo built, and its disk image."""
    title, identifier, says = APPS[crate]
    out = pathlib.Path("target", "package")
    stage = out / title
    app = stage / (title + ".app")
    shutil.rmtree(stage, ignore_errors=True)
    for part in ("MacOS", "Frameworks", "Resources"):
        (app / "Contents" / part).mkdir(parents=True)
    program = app / "Contents" / "MacOS" / crate
    shutil.copy2(built, program)

    # The libraries, each beside the others under the name of its file, and every name that
    # anything loads one by turned into its place in there.
    files, names = gather(built)
    frameworks = app / "Contents" / "Frameworks"
    copies = {real: frameworks / name for real, name in files.items()}
    for real, copy in copies.items():
        shutil.copyfile(real, copy)
        copy.chmod(0o644)
    for user, loaded in names.items():
        copy = program if user == str(built) else copies[user]
        change = []
        for name, real in loaded.items():
            change += ["-change", name, INSIDE + files[real]]
        if copy != program:
            change += ["-id", INSIDE + copy.name]
        for rpath in commands(copy, ("LC_RPATH", "path")):
            change += ["-delete_rpath", rpath]
        if change:
            # It warns that the signature no longer holds: signed anew below.
            run("install_name_tool", *change, str(copy), quiet=True)

    code = [*copies.values(), program]
    info = {
        "CFBundleName": title,
        "CFBundleDisplayName": title,
        "CFBundleExecutable": crate,
        "CFBundleIconFile": crate,
        "CFBundleIdentifier": identifier,
        "CFBundlePackageType": "APPL",
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
        "LSMinimumSystemVersion": oldest_system(code),
        "LSApplicationCategoryType": "public.app-category.video",
        "NSHighResolutionCapable": True,
        "NSHumanReadableCopyright": "GPL-3.0-or-later",
        **says(),
    }
    with open(app / "Contents" / "Info.plist", "wb") as file:
        plistlib.dump(info, file)
    icon(crate, app / "Contents" / "Resources")
    (app / "Contents" / "Resources" / "LIBRARIES.txt").write_text(said_of(title, files))
    shutil.copyfile("LICENSE", app / "Contents" / "Resources" / "LICENSE")

    # From the inside out: what a signature covers has to be signed already.
    how = ["--force", "--sign", sign]
    if sign != "-":
        how += ["--options", "runtime", "--timestamp"]
    for path in [*copies.values(), app]:
        run("codesign", *how, str(path), quiet=True)

    # Nothing in there may load anything from outside but the system's own.
    for path in code:
        for name in loads(path):
            inside = name.startswith(INSIDE) and (frameworks / name[len(INSIDE) :]).exists()
            if not (name.startswith(SYSTEM) or inside):
                sys.exit("%s still loads %s" % (path, name))
    run("codesign", "--verify", "--deep", "--strict", str(app), quiet=True)

    os.symlink("/Applications", stage / "Applications")
    image = out / ("%s-%s-%s.dmg" % (title, version, os.uname().machine))
    # macOS 27 says this is deprecated for `diskutil image create`, which older ones lack.
    made = ["-volname", title, "-srcfolder", str(stage), "-ov", "-format", "UDZO"]
    run("hdiutil", "create", *made, str(image), quiet=True)
    run("hdiutil", "verify", str(image), quiet=True)

    size = sum(path.stat().st_size for path in app.rglob("*") if path.is_file())
    oldest = info["LSMinimumSystemVersion"]
    print("%s: %d libraries, %.0f MB, for macOS %s or later" % (app, len(files), size / 1e6, oldest))
    print("%s: %.0f MB" % (image, image.stat().st_size / 1e6))


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--sign", default="-", help="a signing identity; ad hoc without one")
    parser.add_argument("--debug", action="store_true", help="take the debug build")
    parser.add_argument("--only", choices=sorted(APPS), help="one of the two programs")
    args = parser.parse_args()
    if sys.platform != "darwin":
        sys.exit("this makes macOS applications, on macOS")

    wanted = [args.only] if args.only else sorted(APPS)
    build = ["cargo", "build", *([] if args.debug else ["--release"])]
    for name in wanted:
        build += ["-p", name]
    run(*build, quiet=True)
    packages = json.loads(run("cargo", "metadata", "--no-deps", "--format-version", "1"))
    for name in wanted:
        version = next(p["version"] for p in packages["packages"] if p["name"] == name)
        built = pathlib.Path("target", "debug" if args.debug else "release", name)
        package(name, built, version, args.sign)
    print("signed %s" % ("ad hoc" if args.sign == "-" else "as " + args.sign))


if __name__ == "__main__":
    main()
