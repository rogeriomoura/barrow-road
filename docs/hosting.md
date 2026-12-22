# Hosting a server for friends

The server has to run somewhere that is always on. These steps put it on [Fly.io](https://fly.io), which needs an account with a card. One small machine and 1 GB of disk were about $2.35 a month in December 2026; check [their prices](https://fly.io/pricing/). Traffic is billed on top, but there is little of it: about 26 MB an hour for each player in town. Players connect over TLS, which Fly provides.

## The first time

Add the card before anyone plays. Without one the account is a trial, and Fly stops the server every five minutes; `fly logs` says so.

Install the tool (`brew install flyctl` on a Mac) and log in with `fly auth login`. Then, from this repository, with a name of your own in place of `my-valley`:

```sh
fly apps create my-valley
fly ips allocate-v4 --shared --app my-valley
fly ips allocate-v6 --app my-valley
fly deploy --app my-valley --ha=false
```

The two addresses are free. Say no if `fly deploy` offers a dedicated IPv4, which costs $2 a month more; `fly ips list` shows what the app has.

`--ha=false` matters: without it Fly may start two machines, which would be two separate worlds.

Players type `my-valley.fly.dev` as the server. The game to give them is on the releases page, and [playing.md](playing.md) tells them how to open it.

`primary_region` in `fly.toml` says where the machine runs. Before the first deploy, set it to somewhere near most of your players (`fly platform regions` lists them). The world's disk stays in that region.

## Afterwards

| To | Run |
| --- | --- |
| Put a new version up | `fly deploy --app my-valley --ha=false` |
| See who joins and leaves | `fly logs --app my-valley` |
| Check that it is up | `fly status --app my-valley` |
| List the daily backups, kept 14 days | `fly volumes list --app my-valley`, then `fly volumes snapshots list VOLUME_ID` |
| Stop paying for it, and lose the world | `fly apps destroy my-valley` |

A new version takes the server down for a few seconds. Every character is saved first, and players come back by joining again. When a change raises `PROTOCOL`, older games are turned away with a note to download the new one, so publish the release before you deploy.

Never set `BARROW_DEV` on a server that others can reach: it lets every player give themselves anything.

### Going back to a backup

A backup comes back as a new disk, and a machine keeps the disk it was made with, so the machine is made again:

1. `fly volumes create valley --snapshot-id SNAPSHOT_ID --region REGION --app my-valley`, with the region the first disk is in.
2. `fly machine destroy MACHINE_ID --force --app my-valley` (`fly status` shows the number). The old disk stays.
3. `fly volumes destroy OLD_VOLUME_ID --app my-valley`, or the next machine may pick the old disk. Its own backups go with it, so be sure of the new one first.
4. `fly deploy --app my-valley --ha=false`.

These steps have not been tried yet. Try them once on a spare app before you need them.

## Publishing the game

Raise `version` in `Cargo.toml`, commit, then push a tag with the same number, such as `v0.1.0`. GitHub builds the downloads for each system and puts them on the releases page.

## Somewhere else

The `Dockerfile` runs on any machine with Docker. It keeps the saves in `/data`, listens on port 7070, and refuses joins without a password. The connection it speaks is open, so put a TLS proxy in front of it. If the proxy sends the PROXY protocol (version 1), set `BARROW_PROXY`.
