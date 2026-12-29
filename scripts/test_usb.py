"""Exercise file-only USB packaging with fixtures. No physical devices involved."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import usb


class BundleTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.temp = Path(tmp.name)
        self.binary = self.temp/'binary'
        self.out = self.temp/'result'
        self.root = self.out/'Timor-USB'
        self.args = 'boot=live components username=timor nopersistence'
        for name in ('EFI/boot/bootx64.efi', 'EFI/boot/grubx64.efi', '.disk/info',
                     '.disk/live-uuid-amd64', 'live/filesystem.squashfs',
                     'live/vmlinuz-6.12.5+deb13-amd64', 'live/initrd.img-6.12.5+deb13-amd64'):
            p = self.binary/name
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_bytes(name.encode('ascii'))

    def build(self):
        usb.bundle(self.binary, self.out, self.args)

    def test_complete(self):
        self.build()
        self.assertEqual({p.name for p in self.root.iterdir()}, set(usb.ROOTS))
        self.assertTrue((self.root/'EFI/BOOT/BOOTX64.EFI').exists())
        self.assertTrue((self.root/'.disk/live-uuid-amd64').exists())
        cfg = (self.root/'boot/grub/grub.cfg').read_text()
        self.assertEqual(cfg.count('linux /live/vmlinuz '+self.args), 2)
        self.assertIn('nomodeset', cfg)
        self.assertEqual(cfg.count('persistence-label=timor-home'),1)
        self.assertNotIn('persistence-label=',cfg.split('menuentry')[1])
        self.assertIn('persistence-media=removable-usb',cfg)
        self.assertIn('persistence-storage=file',cfg)
        self.assertTrue((self.root/'live/initrd.img').is_file())
        self.assertEqual(usb.manifest(self.root), (self.out/'SHA256SUMS.txt').read_text())

    def test_existing_files(self):
        self.root.mkdir(parents=True)
        other = self.root/'important.txt'
        other.write_text('keep')
        with self.assertRaises(FileExistsError):
            self.build()
        self.assertEqual(other.read_text(),'keep')
        self.assertEqual(list(self.root.iterdir()),[other])

    def test_missing_loader(self):
        (self.binary/'EFI/boot/bootx64.efi').rename(self.binary/'loader.old')
        with self.assertRaises(ValueError):
            self.build()
        self.assertFalse(self.root.exists())

    def test_missing_pair(self):
        next((self.binary/'live').glob('initrd.img-*')).rename(self.binary/'bad-name')
        with self.assertRaises(ValueError):
            self.build()

    def test_fat_limit(self):
        with patch.object(usb, 'FAT_LIMIT', 8), self.assertRaises(ValueError):
            self.build()
        self.assertFalse(self.root.exists())

    def test_checksum_error(self):
        self.build()
        (self.root/'live/vmlinuz').write_bytes(b'changed')
        with self.assertRaisesRegex(ValueError, 'checksum mismatch'):
            usb.test_disk(self.out, self.temp)
        self.assertFalse((self.temp/'virtual-usb.img').exists())

    def test_existing_virtual_disk(self):
        self.build()
        img = self.temp/'virtual-usb.img'
        img.write_bytes(b'preserve')
        with self.assertRaises(FileExistsError):
            usb.test_disk(self.out, self.temp)
        self.assertEqual(img.read_bytes(),b'preserve')


if __name__ == '__main__':
    unittest.main(verbosity=2)
