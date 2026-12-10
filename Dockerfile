FROM archlinux:latest AS builder

RUN pacman -Syu --noconfirm --needed rust base-devel

WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src

RUN cargo build --release --locked

FROM archlinux:latest

RUN pacman -Syu --noconfirm --needed archiso

WORKDIR /workspace
COPY --from=builder /src/target/release/eduhoff-arch-install /payload/eduhoff-arch-install
COPY arch-setup /payload/arch-setup
COPY build-iso.sh /build-iso.sh
RUN chmod +x /build-iso.sh

ENTRYPOINT ["/build-iso.sh", "--in-docker"]
