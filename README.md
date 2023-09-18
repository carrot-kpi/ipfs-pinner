![CI](https://github.com/carrot-kpi/ipfs-pinner/actions/workflows/ci.yml/badge.svg)

# Carrot IPFS pinner

This package implements a daemon in Rust that listens for template
creation/specification update/upgrade events from template managers and KPI
token creation events from the factory contract, extracts the specification
CIDs, and pins them to a local IPFS node.

The package has been developed with a double utility in mind: it can either be
used "standalone" with a local IPFS node set up to serve files to the internet
in order to have an "official" Carrot IPFS node where high availability for
Carrot-related files is guaranteed, or it can be used by people wishing to make
Carrot more resilient by simply running the program on their Dappnode (by
installing the Dappnode package which is coming soon), helping to pin files in a
more decentralized way.

## Getting started

The package is developed using Rust, so in order to do anything it's necessary
to install the Rust toolchain on your machine.

In order to simply run the pinner in a sort of "dev" environment locally you
need a configuration file stored wherever you want. The configuration file's
format is the same as the `.config.example.yaml` file at the root of the repo.
Take that file, copy paste it, and rename it to `.config.yaml`, changing the
values that you want. By default, the data regarding contract addresses and
deployment blocks should be correct, so you'd only need to change the websocket
RPC endpoints for each supported chain and the IPFS API endpoint.

> [!IMPORTANT]  
> The program will automatically create the database as specified in the
> Postgres connection string in the config (key `db_connection_string`), but it
> will do so only if the specified user and password combination are correct, so
> double check the Docker Compose configuration to set them right.

A note on the IPFS API and Postgres connection. For convenience the repo
provides a Docker Compose configuration to quickly spin up a local Kubo (Go IPFS
client) and Postgres instance exposing the IPFS API at port 5001 and the
Postgres service at port 5432 of the host machine. If you decide to use the
provided configuration, simply run `docker compose up` to bootstrap the IPFS
node and the Postgres instance locally. The IPFS API endpoint to be used
provided you used this solution would be `http://127.0.0.1:5001`, while the
Postgres connections tring would be
`postgresql://user:password@127.0.0.1:5432/ipfs-pinner`. These are the default
values of the provided `.config.example.yaml`.

Once the `.config.yaml` file is ready to be used and you've optionally
bootstrapped the IPFS node through Docker Compose, and assuming the file is
named exactly `.config.yaml` and placed at the root of this repo, you can just
compile and start the daemon by running:

```
CONFIG_PATH="./.config.yaml" cargo run
```

If the config was set up correctly, at this point you should see the daemon
running smoothly.

An additional env variable `LOG_LEVEL` can be set to regulate which logs will be
shown. Its value can be one of `trace`, `debug`, `info`, `warn` or `error`.

## Building a release binary

Building a release (i.e. optimized) binary is simple, just run:

```
cargo build --release
```

By default, the binary is placed under `/target/release/ipfs-pinner` at the root
of the monorepo. You can run this program as a standalone binary provided you
have set the env variables described in the getting started section.

## Building a Docker image

Building a Docker image is simple, just run:

```
docker build .
```

from the root of the repo

## Building the Dappnode package

TODO
