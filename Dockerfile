FROM debian:trixie
ENV DEBIAN_FRONTEND=noninteractive LANG=C.UTF-8 LC_ALL=C.UTF-8
RUN apt-get -o Acquire::Retries=4 update && apt-get -o Acquire::Retries=4 install -y --no-install-recommends \
    live-build debootstrap debian-archive-keyring ca-certificates util-linux passwd wget gnupg apt-utils cpio rsync file \
    isolinux syslinux-common syslinux-utils grub-efi-amd64-bin grub-pc-bin xorriso \
    squashfs-tools dosfstools mtools xz-utils zstd gzip bzip2 fakeroot \
    python3 cargo rustc gcc libc6-dev libgtk-3-dev pkg-config \
    xvfb xauth xdotool python3-gi gir1.2-gtk-3.0 dbus-x11 librsvg2-common rofi plank xfconf libxfconf-0-3 picom dconf-gsettings-backend pulseaudio pulseaudio-utils flatpak papirus-icon-theme fonts-inter
WORKDIR /source
COPY assets/*.rasi assets/
RUN useradd -m -s /bin/bash timor-test \
 && runuser -u timor-test -- xvfb-run -a sh -ec 'for theme in /source/assets/*.rasi; do echo "Validating $theme"; rofi -rasi-validate "$theme"; done'
COPY Cargo.toml Cargo.lock packages.list ./
COPY src/ src/
COPY assets/ assets/
COPY bin/ bin/
COPY scripts/ scripts/
RUN rustc -Vv && cargo --version && cargo test --offline --locked
RUN cargo build --release --offline --locked
RUN bash scripts/prepare.sh
WORKDIR /build
ENTRYPOINT ["/bin/bash","/source/scripts/build.sh"]
