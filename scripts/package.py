#!/usr/bin/env python3
"""Build the native standalone and create a local portable platform package."""
import argparse
import os
from pathlib import Path
import platform
import shutil
import subprocess

root = Path(__file__).resolve().parents[1]


def make_icns(png, icns):
    """Pack the 1024 px icon into every .icns size with sips and iconutil
    (both ship with macOS)."""
    import tempfile
    with tempfile.TemporaryDirectory() as tmp:
        iconset = Path(tmp) / 'icon.iconset'
        iconset.mkdir()
        for size in [16, 32, 128, 256, 512]:
            for scale, suffix in [(1, ''), (2, '@2x')]:
                px = size * scale
                subprocess.run(['sips', '-z', str(px), str(px), str(png), '--out',
                                str(iconset / f'icon_{size}x{size}{suffix}.png')],
                               check=True, capture_output=True)
        subprocess.run(['iconutil', '-c', 'icns', str(iconset), '-o', str(icns)], check=True)
parser = argparse.ArgumentParser()
parser.add_argument('--skip-build', action='store_true')
args = parser.parse_args()
if not args.skip_build:
    subprocess.run(['cargo', 'build', '--release', '--locked'], cwd=root, check=True)
system = platform.system()
exe = root / 'target' / 'release' / ('dawn-of-drums.exe' if system == 'Windows' else 'dawn-of-drums')
if not exe.is_file():
    raise SystemExit(f'Binary not found: {exe}')
dist = root / 'dist'
dist.mkdir(exist_ok=True)
if system == 'Darwin':
    dest = dist / 'Dawn of Drums.app'
    if dest.exists():
        shutil.rmtree(dest)
    bindir = dest / 'Contents' / 'MacOS'
    resources = dest / 'Contents' / 'Resources'
    bindir.mkdir(parents=True)
    resources.mkdir(parents=True)
    shutil.copy2(exe, bindir / 'dawn-of-drums')
    shutil.copytree(root / 'assets', resources / 'assets')
    shutil.copy2(root / 'LICENSE', resources / 'LICENSE')
    shutil.copy2(root / 'docs' / 'THIRD_PARTY.md', resources / 'THIRD_PARTY.md')
    make_icns(root / 'docs' / 'logo' / 'dawn-of-drums-icon.png', resources / 'Dawn of Drums.icns')
    import plistlib
    with (dest / 'Contents' / 'Info.plist').open('wb') as f:
        plistlib.dump({'CFBundleName': 'Dawn of Drums', 'CFBundleDisplayName': 'Dawn of Drums',
                      'CFBundleIdentifier': 'org.ironroom.soniclaw.standalone',
                      'CFBundleExecutable': 'dawn-of-drums', 'CFBundlePackageType': 'APPL',
                      'CFBundleIconFile': 'Dawn of Drums',
                      'CFBundleShortVersionString': '0.1.0', 'CFBundleVersion': '1',
                      'NSHighResolutionCapable': True, 'LSMinimumSystemVersion': '11.0'}, f)
    subprocess.run(['codesign', '--force', '--deep', '--sign', '-', str(dest)], check=True)
else:
    dest = dist / f'dawn-of-drums-{system.lower()}-{platform.machine()}'
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir()
    shutil.copy2(exe, dest / exe.name)
    if system != 'Windows':
        os.chmod(dest / exe.name, 0o755)
    shutil.copytree(root / 'assets', dest / 'assets')
    for file in ['README.md', 'LICENSE']:
        shutil.copy2(root / file, dest / file)
    shutil.copy2(root / 'docs' / 'THIRD_PARTY.md', dest / 'THIRD_PARTY.md')
print(dest)
