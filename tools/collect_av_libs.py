"""Bundle conda-forge FFmpeg 8 libs next to the frozen executable.

pyglet 2.1 loads libav* via ctypes at runtime, so cx_Freeze misses them.
Usage: python tools/collect_av_libs.py <dist_dir>
"""

import os
import shutil
import struct
import subprocess
import sys

CORE = {
    "win32": (
        "avcodec-62.dll", "avformat-62.dll", "avutil-60.dll",
        "swresample-6.dll", "swscale-9.dll",
    ),
    "darwin": (
        "libavcodec.62.dylib", "libavformat.62.dylib", "libavutil.60.dylib",
        "libswresample.6.dylib", "libswscale.9.dylib",
    ),
    "linux": (
        "libavcodec.so.62", "libavformat.so.62", "libavutil.so.60",
        "libswresample.so.6", "libswscale.so.9",
    ),
}
EXE = {"win32": "brainworkshop.exe", "darwin": "brainworkshop", "linux": "brainworkshop"}


def warn(msg):
    print("WARN:", msg, flush=True)


def conda_lib_dir():
    prefix = os.environ.get("CONDA_PREFIX", "")
    for sub in ("Library/bin", "lib"):
        path = os.path.join(prefix, sub)
        if prefix and os.path.isdir(path):
            return path
    return None


def pe_imports(path):
    """Return DLL names imported by a Windows PE file."""
    with open(path, "rb") as f:
        data = f.read()
    if data[:2] != b"MZ":
        return set()
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe:pe + 4] != b"PE\0\0":
        return set()
    coff = pe + 4
    nsections = struct.unpack_from("<H", data, coff + 2)[0]
    opt_size = struct.unpack_from("<H", data, coff + 16)[0]
    opt = coff + 20
    magic = struct.unpack_from("<H", data, opt)[0]
    dd = opt + (112 if magic == 0x20B else 96)
    imp_rva, _imp_size = struct.unpack_from("<II", data, dd + 8)

    sections = []
    sec = opt + opt_size
    for _ in range(nsections):
        vsize, vaddr, rsize, roff = struct.unpack_from("<IIII", data, sec + 8)
        sections.append((vaddr, max(vsize, rsize), roff))
        sec += 40

    def rva_to_off(rva):
        for vaddr, size, roff in sections:
            if vaddr <= rva < vaddr + size:
                return roff + (rva - vaddr)
        return None

    def read_str(rva):
        off = rva_to_off(rva)
        if off is None:
            return None
        end = data.find(b"\0", off)
        return data[off:end].decode("ascii", "replace") if end != -1 else None

    off = rva_to_off(imp_rva)
    if off is None:
        return set()
    names = set()
    while True:
        desc = data[off:off + 20]
        if len(desc) < 20 or desc == b"\0" * 20:
            break
        name = read_str(struct.unpack_from("<I", desc, 12)[0])
        if name:
            names.add(os.path.basename(name))
        off += 20
    return names


def deps_of(path, lib_dir, system, available):
    found = set()
    try:
        if system == "win32":
            found = {n for n in pe_imports(path) if n in available and n != os.path.basename(path)}
        elif system == "darwin":
            out = subprocess.check_output(["otool", "-L", path], text=True)
            for line in out.splitlines()[1:]:
                base = os.path.basename(line.strip().split(" ")[0])
                if base in available and base != os.path.basename(path):
                    found.add(base)
        elif system == "linux":
            out = subprocess.check_output(["ldd", path], text=True)
            for line in out.splitlines():
                if "=>" in line:
                    rhs = line.split("=>", 1)[1].strip().split(" ")[0]
                    base = os.path.basename(rhs)
                    if base in available and base != os.path.basename(path):
                        found.add(base)
    except Exception as e:
        warn("dep scan %s: %s" % (path, e))
    return found


def fix_rpath(path, system, prefix, is_lib=True):
    try:
        if system == "darwin":
            subprocess.check_call(
                ["install_name_tool", "-add_rpath", "@executable_path", path],
                stdout=subprocess.DEVNULL,
            )
            if is_lib:
                install_name = subprocess.check_output(["otool", "-D", path], text=True).splitlines()[-1].strip()
                if prefix and prefix in install_name:
                    base = os.path.basename(install_name)
                    subprocess.check_call(
                        ["install_name_tool", "-id", "@rpath/" + base, path],
                        stdout=subprocess.DEVNULL,
                    )
            out = subprocess.check_output(["otool", "-L", path], text=True)
            for line in out.splitlines()[1:]:
                ref = line.strip().split(" ")[0]
                if prefix and prefix in ref:
                    base = os.path.basename(ref)
                    subprocess.check_call(
                        ["install_name_tool", "-change", ref, "@rpath/" + base, path],
                        stdout=subprocess.DEVNULL,
                    )
        elif system == "linux":
            subprocess.check_call(["patchelf", "--set-rpath", "$ORIGIN", path], stdout=subprocess.DEVNULL)
    except FileNotFoundError as e:
        warn("rpath tool missing: %s" % e)
    except Exception as e:
        warn("rpath fix %s: %s" % (path, e))


def main():
    if len(sys.argv) != 2:
        raise SystemExit("usage: collect_av_libs.py <dist_dir>")
    dist = sys.argv[1]
    system = sys.platform
    lib_dir = conda_lib_dir()
    if not lib_dir:
        warn("CONDA_PREFIX lib dir not found, skipping av libs")
        return

    available = set(os.listdir(lib_dir))
    core = CORE.get(system, ())
    queue = [name for name in core if name in available]
    for name in core:
        if name not in available:
            warn("core lib missing in %s: %s" % (lib_dir, name))

    # Resolve conda-local transitive dependencies (macOS / Linux).
    seen = set(queue)
    idx = 0
    while idx < len(queue) and system != "win32":
        name = queue[idx]
        idx += 1
        for dep in deps_of(os.path.join(lib_dir, name), lib_dir, system, available):
            if dep not in seen:
                seen.add(dep)
                queue.append(dep)

    for name in queue:
        src = os.path.join(lib_dir, name)
        dst = os.path.join(dist, name)
        shutil.copy2(src, dst, follow_symlinks=True)
        print("bundled", name, flush=True)
        if system != "win32":
            fix_rpath(dst, system, os.environ.get("CONDA_PREFIX", ""))

    # Only the 5 core libs need bare .so names for pyglet's find_library fallback.
    # Transitive deps are resolved by soname from DT_NEEDED, no extra links needed.
    if system == "linux":
        for name in CORE["linux"]:
            if ".so." in name and name in available:
                unversioned = name.split(".so.")[0] + ".so"
                link = os.path.join(dist, unversioned)
                if not os.path.lexists(link):
                    os.symlink(name, link)

    exe = os.path.join(dist, EXE.get(system, "brainworkshop"))
    if os.path.isfile(exe) and system != "win32":
        fix_rpath(exe, system, os.environ.get("CONDA_PREFIX", ""), is_lib=False)


if __name__ == "__main__":
    main()
