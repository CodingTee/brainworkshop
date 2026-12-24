"""Convert bundled .m4a reward music to uncompressed .wav for Linux builds."""

import glob
import os
import subprocess
import sys


def main():
    music_dir = sys.argv[1] if len(sys.argv) > 1 else "dist/res/music"
    files = sorted(glob.glob(os.path.join(music_dir, "**", "*.m4a"), recursive=True))
    if not files:
        raise SystemExit("No .m4a files found under %s" % music_dir)

    for src in files:
        dst = os.path.splitext(src)[0] + ".wav"
        subprocess.check_call(
            ["ffmpeg", "-y", "-v", "error", "-i", src, "-c:a", "pcm_s16le", dst]
        )
        os.remove(src)
        print("converted", os.path.basename(dst))


if __name__ == "__main__":
    main()
