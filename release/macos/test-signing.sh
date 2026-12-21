#!/usr/bin/env bash
# Check the distribution gates without a signing account or a Rust build.
set -euo pipefail
cd "$(dirname "$0")"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

configure() {
  : > "$tmp/env"
  env -i PATH="$PATH" GITHUB_ENV="$tmp/env" "$@" bash configure-signing.sh
}

reject() {
  local reason="$1"
  shift
  if "$@" > "$tmp/result" 2>&1; then
    echo "expected failure: $reason" >&2
    exit 1
  fi
  grep -Fq "$reason" "$tmp/result" || { cat "$tmp/result" >&2; exit 1; }
}

reject "requires Developer ID" configure
[[ ! -s "$tmp/env" ]]
reject "Apple signing is partly configured" configure APPLE_ID=test
reject "External signing is partly configured" configure SIGN_AND_NOTARIZE_SCRIPT_URL=test
configure SIGN_AND_NOTARIZE_SCRIPT_URL=test SIGN_AND_NOTARIZE_BASE_URL=test \
  SIGN_AND_NOTARIZE_API_TOKEN=private SIGN_AND_NOTARIZE_HELPER_URL=test
grep -qx SIGNING_MODE=external "$tmp/env"
! grep -q private "$tmp/env" || exit 1

reject "unsupported signing mode" env -i PATH="$PATH" SIGNING_MODE=adhoc bash package.sh verify universal
reject "Developer ID team is required" env -i PATH="$PATH" bash verify.sh --arch universal preview.dmg

# Only the explicit test flag plus a Universal test filename may omit the team.
test_dmg="$tmp/Winc-test-macos-universal-adhoc-test.dmg"
reject "Developer ID team is required" env -i PATH="$PATH" bash verify.sh --arch universal "$test_dmg"
reject "require a universal preview" env -i PATH="$PATH" bash verify.sh --arch arm64 --adhoc-test "$test_dmg"
reject "without a signing team" env -i PATH="$PATH" APPLE_TEAM_ID=EXAMPLE123 bash verify.sh --arch universal --adhoc-test "$test_dmg"
reject "expected a labeled" env -i PATH="$PATH" bash verify.sh --arch universal --adhoc-test preview.dmg
reject "$test_dmg does not exist" env -i PATH="$PATH" bash verify.sh --arch universal --adhoc-test "$test_dmg"
echo "macOS signing gate tests passed"
