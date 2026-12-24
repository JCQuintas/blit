#!/usr/bin/env node
// The version is kept in package.json, where changesets raises it (docs/decisions/0061).
// The programs take theirs from Cargo.toml: this writes it there and into Cargo.lock.
//
//   node tools/release/version.mjs            writes it
//   node tools/release/version.mjs --check    exits with 1 where the three differ
//   node tools/release/version.mjs --notes    prints what CHANGELOG.md says of this version
import { readFileSync, writeFileSync } from "node:fs";

const root = new URL("../../", import.meta.url);
const read = (name) => readFileSync(new URL(name, root), "utf8");
const version = JSON.parse(read("package.json")).version;

// The first `version = "…"` line of Cargo.toml is `[workspace.package]`'s, which every crate
// takes its own from (tools/package/flatpak.sh reads the same line).
const manifest = read("Cargo.toml").replace(/^version = ".*"$/m, `version = "${version}"`);

// The workspace's own crates are the packages Cargo.lock names no source for.
// ponytail: written as text, without cargo. A crate of ours that shares its name with one
// from crates.io would be referred to with its version, which this does not rewrite: then
// `cargo update --workspace` instead. `cargo build --locked` fails where this went wrong.
const lock = read("Cargo.lock")
  .split("\n[[package]]\n")
  .map((entry, index) =>
    index === 0 || /^source = /m.test(entry)
      ? entry
      : entry.replace(/^version = ".*"$/m, `version = "${version}"`),
  )
  .join("\n[[package]]\n");

const mode = process.argv[2];
if (mode === "--notes") {
  // From this version's heading to the next version's.
  const lines = read("CHANGELOG.md").split("\n");
  const from = lines.indexOf(`## ${version}`);
  if (from < 0) {
    console.error(`CHANGELOG.md says nothing of ${version}`);
    process.exit(1);
  }
  const length = lines.slice(from + 1).findIndex((line) => line.startsWith("## "));
  const notes = lines.slice(from + 1, length < 0 ? undefined : from + 1 + length);
  console.log(notes.join("\n").trim());
} else if (mode === "--check") {
  const differs = ["Cargo.toml", "Cargo.lock"].filter(
    (name) => read(name) !== (name === "Cargo.toml" ? manifest : lock),
  );
  if (differs.length > 0) {
    console.error(
      `${differs.join(" and ")} not at ${version}, the version package.json has: ` +
        "node tools/release/version.mjs writes it there",
    );
    process.exit(1);
  }
} else {
  writeFileSync(new URL("Cargo.toml", root), manifest);
  writeFileSync(new URL("Cargo.lock", root), lock);
  console.log(`Cargo.toml and Cargo.lock at ${version}`);
}
