# Back up, restore and move a self-hosted AFFiNE

`backup.sh` and `restore.sh` cover a deployment made from the official [`compose.yml`](./compose.yml), with uploads in `./data/storage`, settings in `./config` and Postgres in `./data/postgres`. They run on macOS and Linux and need Docker Compose v2.

They follow the [official backup guide](https://docs.affine.pro/self-host-affine/administer/backup-and-restore). They do not cover:

- Deployments from before 0.27.4 that keep their data at the paths set in `.env`.
- Uploads kept in S3-compatible storage. Back those up with your storage provider.

## Back up

Run this while AFFiNE is running. Replace `~/affine` with the folder that holds your Compose file.

```sh
./backup.sh --dir ~/affine --output ~/affine-backups
```

This writes one archive, such as `affine-backup-20261230-140000.tar.gz`, with:

- a Postgres dump, which is a consistent snapshot of the database
- `data/storage` and `config`, including `private.key`
- the Compose file and `.env`, if there is one

AFFiNE stays available during the backup. The database is dumped before the files are copied, so files uploaded in between are included as harmless extras. A file deleted in those few seconds could be missing. Add `--stop` to rule that out: AFFiNE is stopped during the backup and started again afterwards.

The archive is not encrypted, and it contains your documents and private key. Keep it private, and keep a copy on another machine. Old archives are never deleted for you.

To back up every night at 3:00, add a line like this with `crontab -e`, using full paths:

```
0 3 * * * /path/to/backup.sh --dir /path/to/affine --output /path/to/backups
```

If cron cannot find `docker`, add a `PATH=` line above it that includes the folder shown by `command -v docker`.

## Restore

```sh
./restore.sh --dir ~/affine ~/affine-backups/affine-backup-20261230-140000.tar.gz
cd ~/affine
docker compose up -d
```

`restore.sh` starts Postgres and loads the data, but leaves AFFiNE stopped so that you can check the settings first.

If the folder already has data, `restore.sh` changes nothing and exits. To replace that data, add `--force`. It stops AFFiNE and renames the current folders to `data.before-restore-<date>` and `config.before-restore-<date>`. Delete those only once you have checked the restored copy.

A Compose or `.env` file already in the folder is kept. Restore with the same AFFiNE version that made the backup, or a newer one, never an older one. `restore.sh` prints the images that were in use. If your Compose file uses a moving tag such as `stable`, consider pinning a version, such as `0.27.5`.

To try a restore, use another machine. The official Compose file has fixed project and container names, so two copies cannot run on one machine. `restore.sh` refuses to touch a deployment that was started from another folder.

## Move to a new machine

1. On the old machine, stop the AFFiNE server so that nobody can write to the old copy, take a last backup, then stop the rest:

   ```sh
   (cd ~/affine && docker compose stop affine)
   ./backup.sh --dir ~/affine --output ~/affine-backups
   (cd ~/affine && docker compose stop)
   ```

2. Copy the archive, `backup.sh` and `restore.sh` to the new machine, for example with `scp`.

3. On the new machine, install Docker with Compose v2 and restore into a new folder:

   ```sh
   ./restore.sh --dir ~/affine affine-backup-20261230-140000.tar.gz
   ```

   On Linux, use `sudo` if your user cannot run `docker`.

4. Set the new address in `~/affine/config/config.json`. Use exactly what you will type in the browser, including `http` or `https` and the port:

   ```json
   {
     "server": {
       "externalUrl": "http://192.168.1.20:3010"
     }
   }
   ```

   Change only that value and leave the rest of the file as it is. If `externalUrl` was ever saved in the Admin Panel, that value is in the database and wins over the file, so change it in the Admin Panel after starting.

5. Start AFFiNE:

   ```sh
   cd ~/affine && docker compose up -d
   ```

6. Open the new address, sign in, and check a few documents and an image or attachment. In the desktop and mobile apps, add the server again under its new address.

7. Keep the old machine's `data` and `config` folders until you are sure that everything arrived. Set up the nightly backup on the new machine.

For access from outside your home network, put AFFiNE behind a VPN or an HTTPS reverse proxy, and set `externalUrl` to that `https://` address.
