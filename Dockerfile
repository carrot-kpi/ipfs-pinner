FROM rust:bookworm AS builder

WORKDIR /app
RUN cargo init

COPY Cargo.toml Cargo.toml
RUN cargo fetch

COPY src src
COPY abis abis
COPY migrations migrations
COPY build.rs build.rs
RUN cargo build --release --offline

FROM debian:bookworm-slim AS runner

RUN apt-get -y update
RUN apt-get -y install curl
RUN apt-get -y install postgresql

WORKDIR /app
COPY --from=builder /app/target/release/ipfs-pinner /app/ipfs-pinner

RUN groupadd -r ipfs-pinner-runners
RUN useradd -r -g ipfs-pinner-runners ipfs-pinner-runner
USER ipfs-pinner-runner

ARG CONFIG_PATH
ENV CONFIG_PATH=$CONFIG_PATH

ARG RUST_LOG
ENV RUST_LOG=$RUST_LOG

ENTRYPOINT ["/app/ipfs-pinner"]
