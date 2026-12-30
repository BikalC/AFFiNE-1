#!/usr/bin/env bash
#
# Restore an archive made by backup.sh. See backup-and-restore.md.
# Works with the bash 3.2 and BSD tar on macOS.

set -euo pipefail
umask 077

usage() {
  cat <<'USAGE'
Usage: restore.sh [--dir DIR] [--force] ARCHIVE

Restores the database, data/storage and config into DIR, then stops before
starting AFFiNE so that you can check the settings first.

  --dir DIR   Deployment folder to restore into (default: .)
  --force     Restore even if DIR already holds a deployment. AFFiNE is stopped,
              and the current data and config folders are renamed, not deleted.
  -h, --help  Show this help

A Compose or .env file already in DIR is kept. Otherwise the archive's is used.
USAGE
}

die() {
  echo "restore.sh: $*" >&2
  exit 1
}

deploy_dir=.
archive=
force=false
while [ $# -gt 0 ]; do
  case $1 in
    --dir)
      [ -n "${2:-}" ] || die "--dir needs a folder"
      deploy_dir=$2
      shift 2
      ;;
    --force)
      force=true
      shift
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    -*)
      usage >&2
      die "unknown argument: $1"
      ;;
    *)
      [ -z "$archive" ] || die "only one archive can be restored"
      archive=$1
      shift
      ;;
  esac
done

if [ -z "$archive" ]; then
  usage >&2
  exit 1
fi
[ -f "$archive" ] || die "$archive not found"
docker compose version >/dev/null 2>&1 || die "Docker Compose v2 ('docker compose') is required"

archive=$(cd "$(dirname "$archive")" && pwd)/$(basename "$archive")
mkdir -p "$deploy_dir"
cd "$deploy_dir"
deploy_dir=$(pwd)

# True if the path holds anything, or cannot be read to find out.
in_use() {
  [ -e "$1" ] || [ -L "$1" ] || return 1
  [ -d "$1" ] && [ -r "$1" ] || return 0
  [ -n "$(ls -A "$1")" ]
}

if ! $force; then
  for path in data config; do
    ! in_use "$path" ||
      die "$deploy_dir/$path already has data; nothing was changed. Use --force to set it aside and restore"
  done
fi

# Unpack beside the target, so that moving into place is a rename.
work_dir=$(mktemp -d "$deploy_dir/.affine-restore.XXXXXX")
cleanup() {
  status=$?
  trap - EXIT
  rm -rf "$work_dir"
  exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

echo "Unpacking $archive"
tar -xzof "$archive" -C "$work_dir" || die "could not unpack the archive"
grep -qx 'format: 1' "$work_dir/backup-info.txt" 2>/dev/null || die "not an archive made by backup.sh"
for path in affine.dump data/storage config; do
  [ -e "$work_dir/$path" ] || die "the archive has no $path"
done

has_compose_file() {
  for file in compose.yaml compose.yml docker-compose.yaml docker-compose.yml; do
    [ ! -f "$1/$file" ] || return 0
  done
  return 1
}

if has_compose_file "$deploy_dir"; then
  echo "Keeping the Compose file already in $deploy_dir"
else
  has_compose_file "$work_dir" || die "no Compose file in $deploy_dir or in the archive"
  for file in "$work_dir"/*compose*.y*ml; do
    cp "$file" "$deploy_dir/"
  done
fi
if [ -f "$work_dir/.env" ] && [ ! -f .env ]; then
  cp "$work_dir/.env" .env
fi
docker compose config --quiet || die "the Compose file is not usable"

# Every copy of the official Compose file uses the project name "affine", so
# 'docker compose' here could stop a stack that was started from another folder.
containers=$(docker compose ps --all --quiet)
for id in $containers; do
  owner=$(docker inspect --format '{{index .Config.Labels "com.docker.compose.project.working_dir"}}' "$id")
  [ "$owner" -ef "$deploy_dir" ] ||
    die "a stack from $owner uses the same project name on this machine; it was not touched"
done

if [ -n "$containers" ]; then
  $force || die "this deployment already has containers; use --force to replace it"
  echo "Stopping the current deployment"
  docker compose down
fi

aside=before-restore-$(date +%Y%m%d-%H%M%S)
for path in data config; do
  if in_use "$path"; then
    mv "$path" "$path.$aside"
    echo "Moved the current $path to $path.$aside"
  elif [ -d "$path" ]; then
    rmdir "$path"
  fi
done
mkdir data
mv "$work_dir/data/storage" data/storage
mv "$work_dir/config" config

echo "Starting an empty database"
docker compose up -d postgres
# While it initializes, the image runs a temporary server on the Unix socket
# only, so ask over TCP to be sure that this is the real one.
tries=0
until docker compose exec -T postgres pg_isready -q -h 127.0.0.1 </dev/null; do
  tries=$((tries + 1))
  [ "$tries" -lt 90 ] || die "Postgres did not start; see 'docker compose logs postgres'"
  sleep 2
done

echo "Restoring the database"
# shellcheck disable=SC2016 # expanded inside the container
docker compose exec -T postgres sh -c \
  'exec pg_restore -U "$POSTGRES_USER" -d "${POSTGRES_DB:-$POSTGRES_USER}" --no-owner --no-privileges --single-transaction --exit-on-error' \
  <"$work_dir/affine.dump" ||
  die "the database restore failed. Do not start AFFiNE. Fix the cause and run again with --force"

echo
echo "Restored $(sed -n 's/^created: /the backup from /p' "$work_dir/backup-info.txt") into $deploy_dir"
echo "Images in use when it was made:"
grep '^  ' "$work_dir/backup-info.txt"
echo
echo "Next: if the address changed, set server.externalUrl in config/config.json."
echo "Then start AFFiNE with: docker compose up -d"
