#!/usr/bin/env python3
"""Copy SOURCE to DEST, reading it with O_DIRECT into a page-aligned buffer.

usage: direct_read.py SOURCE DEST [MEBIBYTES]

A direct read takes a buffer aligned as the device's queue asks
(`queue/dma_alignment`: 511 for virtio-blk, SCSI and loop devices, 3 for
NVMe). GNU dd aligns its buffer to the page; the dd of uutils coreutils
0.8.0 and 0.10.0 does not, and its `iflag=direct` read fails with EINVAL on
every device that asks for more than NVMe does. An anonymous mapping starts on a
page, so the read here is one any such device accepts.
"""

import mmap
import os
import sys

CHUNK = 1 << 20


def copy(source: str, dest: str, limit: int | None) -> int:
    fd = os.open(source, os.O_RDONLY | os.O_DIRECT)
    try:
        buf = mmap.mmap(-1, CHUNK)
        done = 0
        with open(dest, "wb") as out:
            while limit is None or done < limit:
                got = os.readv(fd, [buf])
                if got == 0:
                    break
                if limit is not None:
                    got = min(got, limit - done)
                out.write(buf[:got])
                done += got
        return done
    finally:
        os.close(fd)


def main(argv: list[str]) -> int:
    if len(argv) not in (3, 4):
        sys.stderr.write(__doc__)
        return 2
    limit = int(argv[3]) * CHUNK if len(argv) == 4 and argv[3] else None
    try:
        copy(argv[1], argv[2], limit)
    except OSError as e:
        sys.stderr.write(f"direct read: {e.strerror}\n")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
