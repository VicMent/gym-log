#!/usr/bin/env bash
# Builds the phone app. Needs Rune's command line tool, the Android SDK and NDK, a JDK, and these variables:
#   ANDROID_HOME, ANDROID_NDK_LATEST_HOME, JAVA_HOME
#   RUNE_ANDROID_KEYSTORE, RUNE_ANDROID_KEY_ALIAS, RUNE_ANDROID_STORE_PASS
# Always sign with the same key, so an update keeps your notes.
set -euo pipefail
cd "$(dirname "$0")/app"
rune android build --release --abi arm64-v8a --res res --source android --target-dir ../target --out-dir ../target/phone "$@"
