FROM rust:bullseye AS base

WORKDIR /ipfs-pinner
RUN cargo init
COPY Cargo.toml Cargo.toml
RUN cargo fetch
COPY src src
COPY abis abis
COPY migrations migrations
COPY build.rs build.rs
RUN cargo build --release --offline

FROM debian:bullseye-slim AS runner
RUN apt-get -y update
RUN apt-get -y install curl
RUN apt-get -y install postgresql
COPY --from=base /ipfs-pinner/target/release/ipfs-pinner /ipfs-pinner

ARG CONFIG_PATH
ENV CONFIG_PATH=$CONFIG_PATH

ARG RUST_LOG
ENV RUST_LOG=$RUST_LOG

CMD ["/ipfs-pinner"]
