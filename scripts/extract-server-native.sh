#!/usr/bin/env bash
# Copy the prebuilt server-native modules out of a published AFFiNE image.
# usage: extract-server-native.sh <image> <output dir>
set -euo pipefail

image=$1
out=$2

# Pin a moving tag once, so that every platform comes from the same release.
digest=$(docker buildx imagetools inspect "$image" --format '{{json .Manifest}}' | jq -r .digest)
repo=${image%%@*}
if [[ "${repo##*/}" == *:* ]]; then repo=${repo%:*}; fi
echo "Using $repo@$digest"

# The server bundle references all three files, whatever platforms are published.
for target in linux/amd64=x64 linux/arm64=arm64 linux/arm/v7=armv7; do
  platform=${target%=*}
  file="server-native.${target#*=}.node"
  docker pull --quiet --platform "$platform" "$repo@$digest" > /dev/null
  container=$(docker create --platform "$platform" "$repo@$digest")
  docker cp "$container:/app/dist/$file" "$out/$file"
  docker rm "$container" > /dev/null
done
