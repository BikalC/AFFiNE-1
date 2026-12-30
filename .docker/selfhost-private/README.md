# Private self-hosted AFFiNE

The official 0.27.5 release compose file, with these changes:

- Port 3010 is published on `127.0.0.1` only, so nobody else on the network can
  open AFFiNE and claim the admin account first.
- The database needs a password, kept in `.env`.
- Redis is pinned to major version 8.

`.env`, `config/` (which holds the server's private key) and `data/` are ignored
by git. `git clean -fdx` deletes ignored files, so never run it in this clone.

Run every command below from this folder unless it says otherwise.

## New install

If you already run AFFiNE, skip to the next section.

```sh
cp .env.example .env
openssl rand -hex 24   # put the result in .env as POSTGRES_PASSWORD
mkdir config
cp ../selfhost/config.json.example config/config.json
docker compose up -d
```

Open http://localhost:3010 and create the admin account.

## Move the existing local install

This copies the data and leaves `affine-selfhost` untouched as your way back.
Do it before starting this setup for the first time.

1. Stop the old stack, so that the database files are safe to copy:

   ```sh
   cd /Users/bikalchalise/AFFINE
   docker compose -f affine-selfhost/docker-compose.yml down
   ```

2. Copy the config and data. The check stops you from copying over an existing
   install:

   ```sh
   cd .docker/selfhost-private
   if [ -e data ] || [ -e config ]; then
     echo 'data or config already exists here, stopping'
   else
     cp -a ../../affine-selfhost/config ../../affine-selfhost/data .
   fi
   ```

3. Create `.env` and set `POSTGRES_PASSWORD` in it to the generated value:

   ```sh
   cp .env.example .env
   openssl rand -hex 24
   ```

4. The old database accepts connections without a password. Give it the one from
   `.env` and make it required:

   ```sh
   docker compose up -d --wait postgres
   docker compose exec -T -u postgres postgres sh -e <<'EOF'
   echo "ALTER USER affine PASSWORD :'pw'; SELECT pg_reload_conf();" > /tmp/pw.sql
   sed -i 's/^host all all all trust$/host all all all scram-sha-256/' "$PGDATA/pg_hba.conf"
   psql -v ON_ERROR_STOP=1 -v pw="$POSTGRES_PASSWORD" -U affine -d affine -f /tmp/pw.sql
   EOF
   ```

5. Start everything, then sign in with your existing account and check your
   workspaces:

   ```sh
   docker compose up -d
   ```

To go back, run `docker compose down` here, then
`docker compose -f affine-selfhost/docker-compose.yml up -d` from
`/Users/bikalchalise/AFFINE`. Edits made after the move stay in the new copy.
Both setups use the same container names, so run only one at a time. Delete
`affine-selfhost` once you are happy with the new one.

## Expose it on a NAS or server

1. Create the admin account first, while AFFiNE is still on `127.0.0.1`. From
   another computer, use `ssh -L 3010:localhost:3010 user@server` and open
   http://localhost:3010.
2. In `config/config.json`, set `server.externalUrl` to the address people will
   use, such as `http://192.168.1.20:3010` or `https://notes.example.com`.
3. In `.env`, set `AFFINE_BIND` to the server's LAN address, or to `0.0.0.0` for
   all interfaces. If a reverse proxy on the same machine handles HTTPS, leave it
   at `127.0.0.1`.
4. Run `docker compose up -d`, then `docker compose restart affine`.

Ports published by Docker can bypass host firewalls such as `ufw`. Do not forward
this port from your router; use a VPN or an HTTPS reverse proxy for access from
outside.

## Back up and update

Stop the stack with `docker compose down`, copy `.env`, `config/` and `data/`
somewhere safe, then start it again. To update, take a backup, change the AFFiNE
version in `compose.yml`, and run `docker compose up -d`.
