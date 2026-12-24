"""Zip a directory while preserving symlinks as symlink entries.

zipfile/shutil.make_archive follow symlinks and store full copies, which
doubles large versioned .so libraries. Store symlinks as Unix symlink entries
instead so unpackers recreate the link.
"""

import os
import sys
import zipfile


def add_dir(zf, root, base):
    for entry in sorted(os.listdir(root)):
        path = os.path.join(root, entry)
        arcname = (base + "/" + entry) if base else entry
        if os.path.islink(path):
            zi = zipfile.ZipInfo(arcname)
            zi.create_system = 3
            zi.external_attr = (0o120777 << 16) & 0xFFFF0000
            zi.compress_type = zipfile.ZIP_DEFLATED
            zf.writestr(zi, os.readlink(path).encode("utf-8"))
        elif os.path.isdir(path):
            add_dir(zf, path, arcname)
        else:
            zf.write(path, arcname, compress_type=zipfile.ZIP_DEFLATED)


def main():
    if len(sys.argv) != 3:
        raise SystemExit("usage: pack_zip.py <dir> <out.zip>")
    src, out = sys.argv[1], sys.argv[2]
    with zipfile.ZipFile(out, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
        add_dir(zf, src, "")
    with zipfile.ZipFile(out) as zf:
        print("packed", out, len(zf.infolist()), "entries")


if __name__ == "__main__":
    main()
