"""Create the UEFI file bundle and a disposable virtual disk for CI tests."""
from hashlib import file_digest
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys

FAT_LIMIT = (1 << 32) - 1
ROOTS = ('EFI', 'boot', 'live', '.disk')


def digest(path):
    with path.open('rb') as f:
        return file_digest(f, 'sha256').hexdigest()


def manifest(root):
    paths = sorted(f for f in root.rglob('*') if f.is_file())
    return ''.join(f'{digest(f)}  {f.relative_to(root).as_posix()}\n' for f in paths)


def bundle(binary, output, args):
    """Use the same boot chain, initramfs and root FS as the tested ISO."""
    root = output/'Timor-USB'
    if root.exists() or (output/'SHA256SUMS.txt').exists():
        raise FileExistsError('Refusing to replace an existing bundle')
    boot = next(p for p in binary.iterdir() if p.name.lower() == 'efi')
    efi = next(p for p in boot.iterdir() if p.name.lower() == 'boot')
    files = {'EFI/BOOT/'+p.name.upper(): p for p in efi.iterdir()
             if re.fullmatch(r'(?:boot|grub|mm|fb)x64\.efi', p.name, re.I)}
    if 'EFI/BOOT/BOOTX64.EFI' not in files:
        raise ValueError('Missing x64 UEFI boot loader')
    kernels = sorted((binary/'live').glob('vmlinuz-*-amd64'))
    if len(kernels) != 1:
        raise ValueError(f'Expected a single amd64 kernel, found {kernels}')
    kernel = kernels[0]
    files['live/vmlinuz'] = kernel
    files['live/initrd.img'] = kernel.with_name(kernel.name.replace('vmlinuz-', 'initrd.img-'))
    files['live/filesystem.squashfs'] = binary/'live/filesystem.squashfs'
    files['.disk/info'] = binary/'.disk/info'
    for f in (binary/'.disk').glob('live-uuid*'):
        files['.disk/'+f.name] = f
    for name, f in files.items():
        if not f.is_file() or not 0 < f.stat().st_size <= FAT_LIMIT:
            raise ValueError(f'{name} missing, empty or too large for FAT32')
        if not f.resolve().is_relative_to(binary.resolve()):
            raise ValueError(f'Outside binary directory: {name}')
    if 'boot=live' not in args.split() or '\n' in args:
        raise ValueError('Expected live kernel arguments')
    root.mkdir(parents=True)
    for name, f in files.items():
        dest = root/name
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(f, dest)
    config = root/'boot/grub/grub.cfg'
    config.parent.mkdir(parents=True)
    persistent = args.replace('nopersistence','persistence persistence-storage=file persistence-media=removable-usb persistence-label=timor-home')
    config.write_text(f"""set timeout=6
set default=0
menuentry 'Timor OS Live 0.7.0' {{
    linux /live/vmlinuz {args}
    initrd /live/initrd.img
}}
menuentry 'Timor OS Live 0.7.0 - persistent home (second USB)' {{
    linux /live/vmlinuz {persistent}
    initrd /live/initrd.img
}}
menuentry 'Timor OS Live 0.7.0 - basic graphics' {{
    linux /live/vmlinuz {args} nomodeset
    initrd /live/initrd.img
}}
""", encoding='ascii', newline='\n')
    shutil.copyfile(config, root/'EFI/BOOT/grub.cfg')
    (output/'SHA256SUMS.txt').write_text(manifest(root), encoding='ascii', newline='\n')


def test_disk(output, temp):
    """Make a new sparse file in a temporary directory, never open a block device."""
    root = output/'Timor-USB'
    if {p.name for p in root.iterdir()} != set(ROOTS):
        raise ValueError('Unexpected USB root layout')
    if manifest(root) != (output/'SHA256SUMS.txt').read_text(encoding='ascii'):
        raise ValueError('USB checksum mismatch')
    img = temp/'virtual-usb.img'
    size = sum(f.stat().st_size for f in root.rglob('*') if f.is_file())
    # One MBR partition, starting at sector 2048 (1 MiB).
    sectors = (size//(1 << 20) + 256) * 2048
    with img.open('xb') as disk:
        disk.truncate((2048 + sectors)*512)
    subprocess.run(['mkfs.fat','-F','32','-h','2048','--offset=2048','-n','TIMOR',str(img)],check=True)
    with img.open('r+b') as disk:
        disk.seek(446)
        disk.write(struct.pack('<B3sB3sII', 0x80, b'\x20\x21\x00', 0x0c,
                               b'\xfe\xff\xff', 2048, sectors))
        disk.seek(510)
        disk.write(b'\x55\xaa')
    subprocess.run(['mcopy','-s','-i',str(img)+'@@1048576',
                    *(str(root/p) for p in ROOTS),'::/'],check=True)
    return img


if __name__ == '__main__':
    source, dest, params = sys.argv[1:]
    bundle(Path(source),Path(dest),params)
