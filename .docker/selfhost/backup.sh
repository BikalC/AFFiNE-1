#!/usr/bin/env bash
#
# Back up a Docker Compose deployment of AFFiNE into one dated archive.
# See backup-and-restore.md. Works with the bash 3.2 and BSD tar on macOS.

set -euo pipefail
umask 077 # the archive holds private.key and every document

usage() {
  cat <<'USAGE'
Usage: backup.sh [--dir DIR] [--output DIR] [--stop]

Writes affine-backup-YYYYMMDD-HHMMSS.tar.gz, holding a Postgres dump,
data/storage, config, and the Compose and .env files.

  --dir DIR     Deployment folder, where the Compose file is (default: .)
  --output DIR  Where to write the archive (default: DIR/backups)
  --stop        Stop the AFFiNE server while backing up, then start it again.
                Not needed if the server is already stopped.
  -h, --help    Show this help
USAGE
}

die() {
  echo "backup.sh: $*" >&2
  exit 1
}

deploy_dir=.
output_dir=
stop_server=false
while [ $# -gt 0 ]; do
  case $1 in
    --dir | --output)
      [ -n "${2:-}" ] || die "$1 needs a folder"
      if [ "$1" = --dir ]; then deploy_dir=$2; else output_dir=$2; fi
      shift 2
      ;;
    --stop)
      stop_server=true
      shift
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      usage >&2
      die "unknown argument: $1"
      ;;
  esac
done

docker compose version >/dev/null 2>&1 || die "Docker Compose v2 ('docker compose') is required"

# Resolve --output before changing folder, so relative paths mean what they say.
if [ -n "$output_dir" ]; then
  mkdir -p "$output_dir"
  output_dir=$(cd "$output_dir" && pwd)
fi
cd "$deploy_dir"
deploy_dir=$(pwd)
if [ -z "$output_dir" ]; then
  output_dir=$deploy_dir/backups
  mkdir -p "$output_dir"
fi

docker compose config --quiet || die "no usable Compose file in $deploy_dir"

for path in data/storage config; do
  [ -d "$path" ] || die "$deploy_dir/$path not found; only the ./data and ./config layout is supported"
done

# Every copy of the official Compose file uses the project name "affine", so
# 'docker compose' here could reach a stack that was started from another folder.
for id in $(docker compose ps --all --quiet); do
  owner=$(docker inspect --format '{{index .Config.Labels "com.docker.compose.project.working_dir"}}' "$id")
  [ "$owner" -ef "$deploy_dir" ] || die "the running stack belongs to $owner, not $deploy_dir"
done

[ -n "$(docker compose ps --status running --quiet postgres)" ] ||
  die "Postgres is not running; start it with 'docker compose up -d postgres'"

work_dir=$(mktemp -d "$output_dir/.affine-backup.XXXXXX")
stopped_id=
cleanup() {
  status=$?
  trap - EXIT
  rm -rf "$work_dir"
  if [ -n "$stopped_id" ]; then
    echo "Starting the AFFiNE server again"
    docker start "$stopped_id" >/dev/null || status=1
  fi
  exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

if $stop_server; then
  server_id=$(docker compose ps --status running --quiet affine)
  if [ -n "$server_id" ]; then
    echo "Stopping the AFFiNE server"
    stopped_id=$server_id
    docker stop "$server_id" >/dev/null
  fi
fi

# The dump comes before the files. An upload that lands in between is then only
# an extra file, never a document that points at a file missing from the backup.
echo "Dumping the database"
# shellcheck disable=SC2016 # expanded inside the container
docker compose exec -T postgres sh -c \
  'exec pg_dump -U "$POSTGRES_USER" -d "${POSTGRES_DB:-$POSTGRES_USER}" --format=custom' \
  </dev/null >"$work_dir/affine.dump"
docker compose exec -T postgres pg_restore --list <"$work_dir/affine.dump" >/dev/null ||
  die "the database dump is not readable"

{
  echo "format: 1"
  echo "created: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
  echo "images:"
  docker compose config --images | sort -u | sed 's/^/  /'
} >"$work_dir/backup-info.txt"

echo "Archiving the database dump, uploads and settings"
set -- data/storage config
for file in compose.yaml compose.yml docker-compose.yaml docker-compose.yml \
  compose.override.yaml compose.override.yml \
  docker-compose.override.yaml docker-compose.override.yml .env; do
  [ ! -f "$file" ] || set -- "$@" "$file"
done

name=affine-backup-$(date +%Y%m%d-%H%M%S).tar.gz
# COPYFILE_DISABLE keeps macOS from adding "._" files that Linux would restore.
# -h stores the files behind a symbolic link, such as uploads kept on another disk.
COPYFILE_DISABLE=1 tar -czhf "$work_dir/$name" --exclude .DS_Store \
  -C "$work_dir" backup-info.txt affine.dump \
  -C "$deploy_dir" "$@" ||
  die "could not archive every file; if one changed during the backup, run it again or use --stop"
tar -tzf "$work_dir/$name" >/dev/null || die "the archive is not readable"

[ ! -e "$output_dir/$name" ] || die "$output_dir/$name already exists"
mv "$work_dir/$name" "$output_dir/$name"
echo "Backup written to $output_dir/$name"
echo "It contains your documents and private key. Keep it private, and keep a copy on another machine."
