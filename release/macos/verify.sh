#!/usr/bin/env bash
# Verify what a macOS release ships: the .app inside the final DMG. Run after the last
# repackaging and before anything is uploaded.
#
# Distribution checks are mandatory except for explicitly labeled Universal test images.
# Usage: verify.sh --arch <arm64|x86_64|universal> [--adhoc-test] <file.dmg>...
set -euo pipefail

arch=""
adhoc_test=false
artifacts=()
while (($# > 0)); do
  case "$1" in
    --arch) arch="${2:?--arch needs a value}"; shift 2 ;;
    --adhoc-test) adhoc_test=true; shift ;;
    *) artifacts+=("$1"); shift ;;
  esac
done
[[ "$arch" == arm64 || "$arch" == x86_64 || "$arch" == universal ]] || { echo "usage: verify.sh --arch <arm64|x86_64|universal> [--adhoc-test] <file.dmg>..." >&2; exit 2; }
((${#artifacts[@]} > 0)) || { echo "verify: no artifact given" >&2; exit 2; }

if $adhoc_test; then
  [[ "$arch" == universal && -z "${APPLE_TEAM_ID:-}" ]] || {
    echo "ad-hoc tests require a universal preview without a signing team" >&2
    exit 2
  }
  for artifact in "${artifacts[@]}"; do
    [[ "$artifact" == *-macos-universal-adhoc-test.dmg ]] || {
      echo "expected a labeled ad-hoc test DMG" >&2
      exit 2
    }
  done
else
  : "${APPLE_TEAM_ID:?a Developer ID team is required for distribution}"
fi

mounts=()
# ${a[@]+"${a[@]}"}: bash 3.2 (macOS, CI runners included) treats an empty
# array as unset under `set -u`.
cleanup() {
  local path
  for path in ${mounts[@]+"${mounts[@]}"}; do
    hdiutil detach -quiet "$path" || hdiutil detach -force -quiet "$path" || true
    rmdir "$path" 2>/dev/null || true
  done
}
trap cleanup EXIT

fail() {
  echo "verify: $*" >&2
  exit 1
}

# version_le A B: true when dotted version A <= B (10.15 < 12.0 < 12.0.1).
version_le() {
  local -a a b
  local i x y
  IFS=. read -r -a a <<<"$1"
  IFS=. read -r -a b <<<"$2"
  for ((i = 0; i < ${#a[@]} || i < ${#b[@]}; i++)); do
    x=${a[i]:-0} y=${b[i]:-0}
    ((10#$x < 10#$y)) && return 0
    ((10#$x > 10#$y)) && return 1
  done
  return 0
}

# Gatekeeper must name the notarized Developer ID as the source. A host with
# assessments disabled accepts anything, so that answer proves nothing.
assess() {
  local output
  output="$(spctl --assess --verbose=2 "$@" 2>&1)" || fail "Gatekeeper rejected ${*: -1}: $output"
  if [[ "$output" != *"source=Notarized Developer ID"* || "$output" == *"override=security disabled"* ]]; then
    fail "Gatekeeper accepted ${*: -1} but not as a notarized Developer ID: $output"
  fi
}

check_team() {
  local team
  # An unsigned file makes codesign fail; that should end in the message below.
  team="$(codesign -dv "$1" 2>&1 | sed -n 's/^TeamIdentifier=//p' || true)"
  [[ "$team" == "$APPLE_TEAM_ID" ]] || fail "$1 is signed by team '${team:-none}', expected $APPLE_TEAM_ID"
}

verify_dmg_signature() {
  local requirement
  # Disk images can report TeamIdentifier=not set even with a valid Developer
  # ID signature. Validate the signing certificate's OU (the Team ID) instead
  # of the CodeDirectory field, and require Apple's Developer ID chain.
  [[ "$APPLE_TEAM_ID" =~ ^[A-Z0-9]{10}$ ]] || fail "APPLE_TEAM_ID must contain 10 uppercase letters or digits"
  requirement="=anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists \
and certificate leaf[field.1.2.840.113635.100.6.1.13] exists and certificate leaf[subject.OU] = \"$APPLE_TEAM_ID\""
  codesign --verify --strict --verbose=2 --test-requirement "$requirement" "$1" \
    || fail "$1 must be signed by a Developer ID Application certificate for team $APPLE_TEAM_ID"
}

verify_app() {
  local app="$1" plist minimum executable binary archs minos slice dev_region nested notice lang
  plist="$app/Contents/Info.plist"
  minimum="$(plutil -extract LSMinimumSystemVersion raw -o - "$plist")" || fail "$plist has no LSMinimumSystemVersion"
  executable="$(plutil -extract CFBundleExecutable raw -o - "$plist")" || fail "$plist has no CFBundleExecutable"
  dev_region="$(plutil -extract CFBundleDevelopmentRegion raw -o - "$plist")" || fail "$plist has no CFBundleDevelopmentRegion"
  [[ "$dev_region" == en ]] || fail "CFBundleDevelopmentRegion is '$dev_region', expected en"
  for lang in en zh-Hans zh-Hant; do
    [[ -f "$app/Contents/Resources/$lang.lproj/ServicesMenu.strings" ]] || fail "missing $lang.lproj/ServicesMenu.strings"
  done

  # Check the deployment target in each slice of both executables.
  for binary in "$app/Contents/MacOS/$executable" "$app/Contents/MacOS/winc-pty"; do
    [[ -f "$binary" ]] || fail "$binary is missing"
    archs="$(lipo -archs "$binary" 2>/dev/null)" || fail "$binary is not a Mach-O executable"
    if [[ "$arch" == universal ]]; then
      [[ "$archs" == "x86_64 arm64" || "$archs" == "arm64 x86_64" ]] || fail "$binary needs both architectures, got '$archs'"
    else
      [[ "$archs" == "$arch" ]] || fail "$binary is built for '$archs', expected $arch"
    fi
    for slice in $archs; do
      minos="$(vtool -arch "$slice" -show-build "$binary" | awk '$1 == "minos" || $1 == "version" { print $2; exit }')" || fail "cannot read the build version of $binary"
      [[ -n "$minos" ]] || fail "$binary ($slice) declares no minimum macOS"
      version_le "$minos" "$minimum" || fail "$binary ($slice) requires macOS $minos, but the app declares $minimum"
      if $adhoc_test; then
        codesign -dv --arch "$slice" "$binary" 2>&1 | grep -Fx 'Signature=adhoc' >/dev/null \
          || fail "$binary ($slice) is missing its ad-hoc signature"
      fi
      echo "  $(basename "$binary"): $slice, macOS $minos+"
    done
  done

  # The remote servers are not in the app: it records them (WINC_REMOTE_SERVERS) and downloads
  # the one an SSH host needs.
  ! compgen -G "$app/Contents/Resources/winc-server-*" >/dev/null \
    || fail "the app carries remote servers"
  if [[ "$arch" == universal ]]; then
    if plutil -p "$plist" | grep -E 'SUFeedURL|SUPublicEDKey|SUEnableAutomaticChecks|WincUpdateFeeds'; then
      fail "universal preview contains update settings"
    fi
  else
    LC_ALL=C grep -aqE 'Linux-x86_64:[0-9]+:[0-9a-f]{64}' "$app/Contents/MacOS/$executable" \
      || fail "the app does not record the remote servers"
  fi

  # The license and the copyright notices, which include those of CPUI.
  for notice in LICENSE NOTICE; do
    [[ -f "$app/Contents/Resources/$notice" ]] || fail "$notice is missing from Resources"
  done

  codesign --verify --deep --strict --verbose=2 "$app"
  if ! $adhoc_test; then
    check_team "$app"
    check_team "$app/Contents/MacOS/winc-pty"
    # Hardened runtime loads the embedded Sparkle framework dynamically.
    check_team "$app/Contents/Frameworks/Sparkle.framework"
    while IFS= read -r -d '' nested; do
      if file -b "$nested" | grep -q Mach-O; then check_team "$nested"; fi
    done < <(find "$app/Contents/Frameworks" -type f -print0)
    xcrun stapler validate "$app"
    assess --type execute "$app"
  fi
  if [[ "$arch" == universal ]]; then
    [[ "$minimum" == 11.0 && "$executable" == winc ]] || fail "unexpected preview deployment target or executable"
    [[ "$(plutil -extract CFBundleIdentifier raw -o - "$plist")" == com.deeix.winc ]] || fail "unexpected preview identifier"
    bash "$(dirname "$0")/smoke-preview.sh" "$app/Contents/MacOS/$executable"
  fi
}

# Exactly one .app per artifact: a second one, or none, means the layout changed.
the_app() {
  local -a apps=("$1"/*.app)
  ((${#apps[@]} == 1)) && [[ -d "${apps[0]}" ]] || fail "expected one .app in $2, found ${#apps[@]}"
  printf '%s\n' "${apps[0]}"
}

shopt -s nullglob
for artifact in "${artifacts[@]}"; do
  [[ -f "$artifact" ]] || fail "$artifact does not exist"
  echo "--- $artifact"
  case "$artifact" in
    *.dmg)
      if $adhoc_test; then
        echo "Testing only: ad-hoc signature, no Apple notarization or Gatekeeper assessment."
        hdiutil verify "$artifact"
      else
        verify_dmg_signature "$artifact"
        xcrun stapler validate "$artifact"
        assess --type open --context context:primary-signature "$artifact"
      fi
      mount="$(mktemp -d)"
      mounts+=("$mount")
      hdiutil attach -nobrowse -noautoopen -readonly -quiet -mountpoint "$mount" "$artifact"
      app="$(the_app "$mount" "$artifact")"
      if [[ "$arch" == universal ]]; then
        [[ -L "$mount/Applications" ]] || fail "missing Applications link"
      fi
      verify_app "$app"
      ;;
    *) fail "$artifact is not a .dmg" ;;
  esac
done
echo "verified ${#artifacts[@]} macOS artifact(s)"
