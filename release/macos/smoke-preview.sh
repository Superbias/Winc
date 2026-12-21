#!/usr/bin/env bash
# Run against the signed app on the mounted image. A stuck process must fail
# verification instead of leaving the job waiting for the runner timeout.
set -euo pipefail
binary="${1:?path to the universal winc executable}"
root="$(cd "$(dirname "$0")/../.." && pwd)"
home="$(mktemp -d)"
trap 'rm -rf "$home"' EXIT
version="$(node "$root/release/common/version.mjs")"
plist="$(dirname "$binary")/../Info.plist"
for key in CFBundleShortVersionString CFBundleVersion; do
  [[ "$(plutil -extract "$key" raw -o - "$plist")" == "$version" ]] || { echo "unexpected $key" >&2; exit 1; }
done

HOME="$home" XDG_CONFIG_HOME="$home/config" XDG_CACHE_HOME="$home/cache" \
  node --input-type=module - "$binary" "$version" <<'JS'
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { join } from "node:path";

const [, , binary, version] = process.argv;
for (const cpu of ["arm64", "x86_64"]) {
  const actual = execFileSync("arch", ["-" + cpu, binary, "--version"], {
    timeout: 15000, killSignal: "SIGKILL", encoding: "utf8",
  }).trim();
  if (actual !== "winc " + version) throw new Error(cpu + " reported " + actual);
  console.log(cpu, actual);
}
const sample = join(process.env.HOME, "smoke-long.md");
let markdown = "# Long preview\n\n";
for (let i = 0; i < 600; i++) {
  markdown += `## Section ${i}\n\nParagraph ${i} **bold** [link](https://example.com/${i}).\n\n`;
}
writeFileSync(sample, markdown);
const output = execFileSync(binary, [sample], {
  env: { ...process.env, WINC_BENCH: "preview" },
  timeout: 45000, killSignal: "SIGKILL", encoding: "utf8",
});
console.log(output);
if (!/\bscroll_frames=300\b/.test(output)) throw new Error("Incomplete Markdown preview smoke test");
JS
