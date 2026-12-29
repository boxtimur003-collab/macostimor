"""Build a blank ext4 file on the CI runner. Accept no destination device."""
from pathlib import Path
import tempfile
import subprocess
import hashlib

def make():
    out = Path('home-template')
    out.mkdir()
    target = out/'timor-home'
    with target.open('xb') as f:
        f.truncate(2048 * 1024 * 1024)
    with tempfile.TemporaryDirectory() as d:
        (Path(d)/'persistence.conf').write_text('/home\n', encoding='ascii')
        subprocess.run(['mkfs.ext4', '-q', '-m', '1', '-L', 'timor-home', '-d', d,
                        '-E', 'lazy_itable_init=1,lazy_journal_init=1', str(target)], check=True)
    subprocess.run(['e2fsck','-fn',str(target)],check=True)
    cfg = subprocess.check_output(['debugfs','-R','cat /persistence.conf',str(target)])
    if cfg.strip()!=b'/home':
        raise ValueError('The template must persist only /home')
    with target.open('rb') as f:
        h = hashlib.file_digest(f,'sha256').hexdigest()
    (out/'SHA256SUMS.txt').write_text(h+'  timor-home\n',encoding='ascii')

if __name__=='__main__':
    make()
