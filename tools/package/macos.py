#!/usr/bin/env python3
"""Makes Blitfin.app and a disk image of it on macOS, with libmpv and all it loads inside.

Run from the repository root:

    python3 tools/package/macos.py [--sign <identity>] [--debug]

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

NAME = "Blitfin"
PACKAGE = "blitfin"
# As in crates/blitfin/src/paths.rs: the settings are kept under it.
IDENTIFIER = "dev.jcquintas.blitfin"
INSIDE = "@executable_path/../Frameworks/"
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


def said_of(files):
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
        "%s is under the GNU General Public License, version 3 or later." % NAME,
        "It comes with these libraries, as Homebrew builds them (https://brew.sh),",
        "each under a licence of its own:",
        "",
    ]
    for (formula, version), names in sorted(formulae.items()):
        licence = licences.get(formula, "see the formula")
        lines.append("%s %s (%s): %s" % (formula, version, licence, ", ".join(sorted(names))))
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--sign", default="-", help="a signing identity; ad hoc without one")
    parser.add_argument("--debug", action="store_true", help="take the debug build")
    args = parser.parse_args()
    if sys.platform != "darwin":
        sys.exit("this makes a macOS application, on macOS")

    profile = "debug" if args.debug else "release"
    run("cargo", "build", "-p", PACKAGE, *([] if args.debug else ["--release"]), quiet=True)
    packages = json.loads(run("cargo", "metadata", "--no-deps", "--format-version", "1"))
    version = next(p["version"] for p in packages["packages"] if p["name"] == PACKAGE)
    built = pathlib.Path("target", profile, PACKAGE)

    out = pathlib.Path("target", "package")
    stage = out / "image"
    app = stage / (NAME + ".app")
    shutil.rmtree(stage, ignore_errors=True)
    for part in ("MacOS", "Frameworks", "Resources"):
        (app / "Contents" / part).mkdir(parents=True)
    program = app / "Contents" / "MacOS" / PACKAGE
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
        "CFBundleName": NAME,
        "CFBundleDisplayName": NAME,
        "CFBundleExecutable": PACKAGE,
        "CFBundleIdentifier": IDENTIFIER,
        "CFBundlePackageType": "APPL",
        "CFBundleInfoDictionaryVersion": "6.0",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
        "LSMinimumSystemVersion": oldest_system(code),
        "LSApplicationCategoryType": "public.app-category.video",
        "NSHighResolutionCapable": True,
        # Asked by the system when the form looks for servers nearby.
        "NSLocalNetworkUsageDescription": "Blitfin looks for Jellyfin servers on your network.",
        "NSHumanReadableCopyright": "GPL-3.0-or-later",
    }
    with open(app / "Contents" / "Info.plist", "wb") as file:
        plistlib.dump(info, file)
    (app / "Contents" / "Resources" / "LIBRARIES.txt").write_text(said_of(files))
    shutil.copyfile("LICENSE", app / "Contents" / "Resources" / "LICENSE")

    # From the inside out: what a signature covers has to be signed already.
    how = ["--force", "--sign", args.sign]
    if args.sign != "-":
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
    image = out / ("%s-%s-%s.dmg" % (NAME, version, os.uname().machine))
    # macOS 27 says this is deprecated for `diskutil image create`, which older ones lack.
    made = ["-volname", NAME, "-srcfolder", str(stage), "-ov", "-format", "UDZO"]
    run("hdiutil", "create", *made, str(image), quiet=True)
    run("hdiutil", "verify", str(image), quiet=True)

    size = sum(path.stat().st_size for path in app.rglob("*") if path.is_file())
    oldest = info["LSMinimumSystemVersion"]
    print("%s: %d libraries, %.0f MB, for macOS %s or later" % (app, len(files), size / 1e6, oldest))
    print("%s: %.0f MB" % (image, image.stat().st_size / 1e6))
    print("signed %s" % ("ad hoc" if args.sign == "-" else "as " + args.sign))


if __name__ == "__main__":
    main()
