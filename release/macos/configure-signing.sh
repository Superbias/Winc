#!/usr/bin/env bash
# Select one Apple signing provider and export only the values later packaging steps use.
set -euo pipefail

: "${GITHUB_ENV:?GITHUB_ENV is required}"
script_dir="$(cd "$(dirname "$0")" && pwd)"

remote_count=0
for name in SIGN_AND_NOTARIZE_SCRIPT_URL SIGN_AND_NOTARIZE_BASE_URL SIGN_AND_NOTARIZE_API_TOKEN SIGN_AND_NOTARIZE_HELPER_URL; do
  [[ -z "${!name:-}" ]] || remote_count=$((remote_count + 1))
done
if ((remote_count > 0 && remote_count < 4)); then
  echo "::error::External signing is partly configured; set all four SIGN_AND_NOTARIZE_* secrets."
  exit 1
fi
if ((remote_count == 4)); then
  # The remote service signs the final app. The build only supplies an ad-hoc app,
  # even when local Apple credentials also exist, so it is not notarized twice.
  printf '%s\n' 'SIGNING_MODE=external' 'APPLE_SIGNING_IDENTITY=-' >> "$GITHUB_ENV"
  exit 0
fi

present=0
missing=()
for name in APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_ID APPLE_PASSWORD; do
  if [[ -n "${!name:-}" ]]; then
    present=$((present + 1))
  elif [[ "$name" != APPLE_CERTIFICATE_PASSWORD ]]; then
    missing+=("$name")
  fi
done
if ((present == 0)); then
  echo "::error::macOS distribution requires Developer ID signing and notarization. Configure an Apple signing provider in the GitHub environment (see release/README.md)."
  exit 1
fi
if ((${#missing[@]} > 0)); then
  echo "::error::Apple signing is partly configured; missing ${missing[*]}."
  exit 1
fi

# Keep the certificate and account credentials out of the compilation environment.
bash "$script_dir/signing-identity.sh" >> "$GITHUB_ENV"
echo 'SIGNING_MODE=apple' >> "$GITHUB_ENV"
