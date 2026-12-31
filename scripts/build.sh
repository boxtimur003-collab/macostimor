#!/bin/bash
set -euo pipefail
cd /build
test "$(dpkg --print-architecture)" = amd64
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
params="boot=live quiet splash components username=timor hostname=timor locales=ru_RU.UTF-8 keyboard-layouts=us,ru keyboard-options=grp:alt_shift_toggle nopersistence"
lb config \
    --mode debian --distribution trixie --architectures amd64 \
    --binary-image iso-hybrid --bootloaders "syslinux grub-efi" \
    --uefi-secure-boot auto --debian-installer none --linux-flavours amd64 \
    --archive-areas 'main non-free-firmware' \
    --firmware-binary false --firmware-chroot false \
    --mirror-bootstrap https://deb.debian.org/debian \
    --mirror-chroot https://deb.debian.org/debian \
    --mirror-binary https://deb.debian.org/debian \
    --mirror-chroot-security https://security.debian.org/debian-security \
    --mirror-binary-security https://security.debian.org/debian-security \
    --debootstrap-options '--include=ca-certificates' \
    --cache-packages false --apt-recommends false --apt-indices false --apt-secure true \
    --chroot-squashfs-compression-type zstd --chroot-squashfs-compression-level 12 \
    --image-name timor --iso-volume TIMOR_LIVE --iso-publisher Timor \
    --bootappend-live "$params"
install -D -m 644 /source/packages.list config/package-lists/timor.list.chroot
install -D -m 755 /source/scripts/0100-overlay.chroot config/hooks/normal/0100-overlay.hook.chroot
install -D -m 755 /source/scripts/0900-timor.hook.chroot config/hooks/live/0900-timor.hook.chroot
mkdir -p config/includes.chroot
cp -a /overlay/. config/includes.chroot/
if [[ ${INSTALLER:-false} == true ]];then
    cat >config/package-lists/installer.list.chroot <<'PACKAGES'
calamares-settings-debian
squashfs-tools
btrfs-progs
efibootmgr
grub-efi-amd64-bin
grub-pc-bin
grub-common
grub2-common
dosfstools
os-prober
PACKAGES
    printf '%s\n' grub-pc cryptsetup-initramfs >config/package-lists/bios.list.binary
    printf '%s\n' grub-efi grub-efi-amd64 grub-efi-amd64-signed shim-signed >config/package-lists/uefi.list.binary
fi
if [[ ${EXTRAS:-false} == true ]];then
    printf '%s\n' kdeconnect wine wine64 easyeffects timeshift xfce4-weather-plugin >config/package-lists/extra.list.chroot
fi
lb build
if [[ ${INSTALLER:-false} == true ]]; then
    test -d binary/dists/trixie/main
    for package in grub-pc grub-efi grub-efi-amd64; do
        test -n "$(find binary/pool -type f -name "$package"'_*.deb' -print -quit)" || {
            echo "Missing offline installer package $package"; exit 1;
        }
    done
    echo 'Verified offline installer repository for BIOS and UEFI'
fi
iso=timor-amd64.hybrid.iso
test -s "$iso"
xorriso -indev "$iso" -report_el_torito plain > /out/boot.txt
grep -Eq 'El Torito boot img.*BIOS' /out/boot.txt
grep -Eq 'El Torito boot img.*UEFI' /out/boot.txt
for file in binary/live/vmlinuz* binary/live/initrd* binary/live/filesystem.squashfs; do
    test -s "$file"
done
test -f chroot.packages.live && cp chroot.packages.live /out/packages.txt
if [ ! -s /out/packages.txt ]; then
    chroot chroot dpkg-query -W >/out/packages.txt
fi
mv "$iso" /out/Timor-OS-0.9.5-amd64.iso
cd /out
sha256sum Timor-OS-0.9.5-amd64.iso >SHA256SUMS.txt
cat SHA256SUMS.txt
# The FAT32 bundle remains Live-only, without the ISO's offline package archive.
python3 /source/scripts/usb.py /build/binary /usb "$params"
