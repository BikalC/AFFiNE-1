# Self-host image from this fork

The official image `ghcr.io/toeverything/affine` never contains changes made in this fork. The **Fork Self-host Image** workflow builds one that does, for `linux/amd64` (a typical NAS or server) and `linux/arm64` (Apple Silicon). It runs only when you start it, on free GitHub-hosted runners, and publishes with the built-in `GITHUB_TOKEN`.

## Before the first run

GitHub turns Actions off in a new fork. Open the **Actions** tab and enable workflows. That also enables upstream's workflows:

| Workflow                                       | Starts by itself on             | In a fork                                                                  |
| ---------------------------------------------- | ------------------------------- | -------------------------------------------------------------------------- |
| Build & Test                                   | pushes to `canary`, every PR    | Large, and some jobs need upstream secrets. Disable it unless you want it. |
| PR Title Lint, Pull Request Labeler            | every PR                        | Small and harmless.                                                        |
| Release Candidates, Copilot Test Automatically | a daily schedule                | GitHub disables schedules in forks. Leave them disabled.                   |
| Submit Release Candidate                       | the end of a Release Candidates | Skips itself outside `toeverything/AFFiNE`.                                |

To disable one, select it in the **Actions** sidebar, then **⋯ > Disable workflow**.

## Build

**Actions > Fork Self-host Image > Run workflow**, pick the branch, and run it. It publishes two tags, listed in the run summary:

- `ghcr.io/bikalc/affine-1:fork`, which moves with every run (the `tag` input changes it)
- `ghcr.io/bikalc/affine-1:<version>-<commit>`, which identifies one build

The package is private at first. Keep it that way: the server code is under the [AFFiNE EE license](../packages/backend/server/LICENSE), which restricts redistribution.

### What comes from the fork, and what does not

The web, mobile and admin apps and the Node.js server are built from the fork. The Rust module, `server-native`, is copied unmodified from the official image named in the `native-image` input, so **changes under `packages/backend/native` or `packages/common/native` are not included**.

This is deliberate. The free self-host allowance (10 seats, 100 GB) is a signed licence that `server-native` checks with a key upstream keeps in its CI secrets. A module compiled without that key grants 0 seats and 0 bytes, so file uploads are refused. Clearing `native-image` compiles the fork's Rust code and gives you such an image, which is useful only for testing Rust changes.

The workflow stops if the official module lacks a function that the fork's code declares. The default, `affine:canary`, suits a fork that is level with upstream `canary`. If the check fails, sync the fork, or name an official tag close to the fork's version. The check compares names only, not behaviour.

## Run

Sign in once on each machine, with a [classic token](https://github.com/settings/tokens) that has only the `read:packages` scope:

```sh
docker login ghcr.io -u BikalC
```

**Back up first.** On start, the image migrates the database to the fork's version. Older images may not work with a migrated database, so the backup is the way back:

```sh
docker compose down
cp -a data data.backup && cp -a config config.backup
```

`.docker/selfhost/compose.yml` takes the image from `AFFINE_IMAGE`. In the folder that holds your compose file, create `.env`:

```sh
AFFINE_IMAGE=ghcr.io/bikalc/affine-1:fork
```

If your compose file is an older copy, first change **both** `image: ghcr.io/toeverything/affine:…` lines (`affine` and `affine_migration`) to:

```yaml
image: ${AFFINE_IMAGE:-ghcr.io/toeverything/affine:stable}
```

Then start it, and repeat this after every new build:

```sh
docker compose pull
docker compose up -d
```

To go back, run `docker compose down`, restore `data` and `config` from the backup, remove `AFFINE_IMAGE` from `.env`, and start again.
