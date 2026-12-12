#!/usr/bin/env python3
"""Extracts samples of real text from the Mac OS Anthology discs (1999).

The Mac OS Anthology is a set of DVD-ROMs from Apple. Discs 1 to 3 of the
1999 set contain the installers of System 7.0 to Mac OS 8.1 in more than 30
languages. Thus they contain real text in most of the encodings of this
crate, all from before the euro sign. `tests/anthology.rs` decodes the
samples that this script writes.

    python3 -I scripts/extract-anthology.py OUTDIR DISC [DISC ...]

Each DISC is the path or the http(s) URL of a disc image. With a URL,
`hdiutil` reads only the bytes that it uses. But over HTTP, `hdiutil` can
give input/output errors for large files, and the script then skips the
image. A local copy of each disc is more reliable. The repository does not
contain the discs or the samples. Put the samples in `data/anthology/`, which
git ignores.

The script runs only on macOS, because it attaches the discs with `hdiutil`. It
attaches them read-only and does not open or run a file from them. It reads
each installer image as data:

- A DiskCopy 4.2 image is a header of 84 bytes, then the volume.
- An NDIF image (Disk Copy 6) keeps a table of chunks in its `bcem`
  resource. A chunk is raw, or compressed with ADC.

The script reads an HFS volume with its own catalog reader. Thus it has the
bytes of each name, as the Finder wrote them. An HFS+ volume keeps names in
Unicode, so the script takes only the documents and the strings from it.

The result line of each image gives the number of problems: damaged resource
forks, damaged string resources, and files that the script cannot read. The
script keeps the data before each problem.

For each volume, the script writes into OUTDIR/<release>/<language>/<image>/:

- `names.bin`: each file and folder name, as a Pascal string.
- `doc-NNN.data`: the data fork of a document of type TEXT or ttro.
- `doc-NNN.runs`: the style runs of that document, from its `styl`
  resource. Each line is the start byte and the font family ID of a run.
  The file is empty if the document has no `styl` resource.
- `strings.bin`: the strings of each `STR#` and `STR ` resource, as Pascal
  strings.
"""

import concurrent.futures
import os
import shutil
import struct
import subprocess
import sys
import tempfile
from collections.abc import Iterator
from typing import BinaryIO, NamedTuple

TEXT_TYPES = frozenset({b"TEXT", b"ttro"})
# The number of images that the script reads at the same time. A disc from a
# URL gets one worker, because hdiutil reads it over HTTP.
LOCAL_WORKERS = 4
REMOTE_WORKERS = 1
ATTEMPTS = 3

# A resource fork: (type, ID) to the data of the resource.
Resources = dict[tuple[bytes, int], bytes]
# An HFS extent record: three (start block, block count) pairs.
Extents = list[tuple[int, int]]
# The samples of a document: its data fork and its style runs.
Document = tuple[bytes, str]
# An installer image and the folder for its samples.
Job = tuple[str, str]


def read_file(path: str) -> bytes:
    with open(path, "rb") as f:
        return f.read()


def write_file(path: str, data: bytes) -> None:
    with open(path, "wb") as f:
        f.write(data)


# ---------------------------------------------------------------- images


def resources(rsrc: bytes) -> tuple[Resources, bool]:
    """Gives a dict of (type, id) to data for a resource fork, and False if
    the fork is damaged. A damaged fork gives the resources before the
    damage."""
    out: Resources = {}
    if len(rsrc) < 16:
        return out, True
    try:
        data, rmap, data_len = struct.unpack(">III", rsrc[:12])
        data_end = min(data + data_len, len(rsrc))
        types = rmap + struct.unpack(">H", rsrc[rmap + 24 : rmap + 26])[0]
        for i in range(struct.unpack(">h", rsrc[types : types + 2])[0] + 1):
            e = types + 2 + 8 * i
            rtype, count, refs = struct.unpack(">4sHH", rsrc[e : e + 8])
            for j in range(count + 1):
                r = types + refs + 12 * j
                rid, _, attr = struct.unpack(">hhI", rsrc[r : r + 8])
                off = data + (attr & 0xFFFFFF)
                size = struct.unpack(">I", rsrc[off : off + 4])[0]
                # A slice past the end gives fewer bytes and no error. Thus
                # examine the end of the resource data here.
                if off + 4 + size > data_end:
                    raise IndexError("the resource goes past the resource data")
                out[(rtype, rid)] = rsrc[off + 4 : off + 4 + size]
    except (struct.error, IndexError):
        return out, False
    return out, True


def adc(src: bytes, size: int) -> bytes:
    """Decompresses Apple Data Compression (ADC)."""
    out = bytearray()
    i, n = 0, len(src)
    while i < n and len(out) < size:
        c = src[i]
        if c & 0x80:
            k = (c & 0x7F) + 1
            out += src[i + 1 : i + 1 + k]
            i += 1 + k
            continue
        if c & 0x40:
            k = (c & 0x3F) + 4
            off = (src[i + 1] << 8) | src[i + 2]
            i += 3
        else:
            k = ((c >> 2) & 0x0F) + 3
            off = ((c & 3) << 8) | src[i + 1]
            i += 2
        start = len(out) - off - 1
        if off + 1 >= k:
            out += out[start : start + k]
        else:
            for j in range(k):
                out.append(out[start + j])
    return bytes(out)


def ndif(path: str, bcem: bytes, dest: str) -> None:
    """Writes the volume of an NDIF image to the file `dest`."""
    sectors: int = struct.unpack(">I", bcem[0x44:0x48])[0]
    count: int = struct.unpack(">I", bcem[0x7C:0x80])[0]
    entries: list[tuple[int, int, int, int]] = []
    for k in range(count):
        e = bcem[0x80 + 12 * k : 0x80 + 12 * k + 12]
        start = int.from_bytes(e[:3], "big")
        off, length = struct.unpack(">II", e[4:12])
        entries.append((start, e[3], off, length))
    with open(path, "rb") as src, open(dest, "wb") as out:
        for k, (start, kind, off, length) in enumerate(entries):
            if kind == 0xFF:
                break
            end = entries[k + 1][0] if k + 1 < len(entries) else sectors
            size = (end - start) * 512
            out.seek(start * 512)
            if kind == 0x83:
                src.seek(off)
                chunk = adc(src.read(length), size)
            elif kind == 0x02:
                src.seek(off)
                chunk = src.read(length)
            elif kind == 0x00:
                chunk = bytes(size)
            else:
                # Type 0x80 is KenCode, a compression that Apple did not
                # document. The Swedish 7.5.3 image uses it for all its
                # chunks. The script does not read such images, because no
                # description of KenCode is available. Other releases give
                # Swedish text, which is Mac OS Roman.
                raise ValueError("NDIF chunk type %#x" % kind)
            out.write(chunk.ljust(size, b"\0"))
        out.truncate(sectors * 512)


def volume(path: str, dest: str) -> str | None:
    """Writes the volume of an installer image to `dest`. Gives the kind of
    image, or None if the file is not an image that the script knows."""
    with open(path, "rb") as f:
        head = f.read(84)
        size = os.fstat(f.fileno()).st_size
    if len(head) == 84 and head[0x52:0x54] == b"\x01\x00":
        data, tags = struct.unpack(">II", head[0x40:0x48])
        if size == 84 + data + tags:
            with open(path, "rb") as f, open(dest, "wb") as out:
                f.seek(84)
                out.write(f.read(data))
            return "DiskCopy 4.2"
    try:
        rsrc = read_file(os.path.join(path, "..namedfork", "rsrc"))
    except OSError:
        return None
    # A damaged fork can have a complete `bcem`. If the `bcem` is not
    # complete, the chunk table is wrong and the NDIF reader fails.
    res, _ = resources(rsrc)
    bcem = res.get((b"bcem", 128))
    if bcem is None:
        return None
    ndif(path, bcem, dest)
    return "NDIF"


def signature(f: BinaryIO, base: int) -> bytes:
    """Gives the signature of the volume at `base`: BD for HFS, H+ or HX for
    HFS+."""
    f.seek(base + 1024)
    return f.read(2)


def partition(vol: str) -> int:
    """Gives the offset of the HFS or HFS+ volume in a disk image.

    A disk image can start with an Apple partition map. The entries of the
    map are 512 bytes apart. On a CD, a block of the map can be 512 or 2048
    bytes. Thus the function tries the two sizes.
    """
    with open(vol, "rb") as f:
        if f.read(2) != b"ER":
            return 0
        f.seek(512)
        count: int = struct.unpack(">I", f.read(8)[4:8])[0]
        for i in range(count):
            f.seek(512 * (1 + i))
            entry = f.read(512)
            if entry[:2] == b"PM" and entry[48:57] == b"Apple_HFS":
                start: int = struct.unpack(">I", entry[8:12])[0]
                for block in (512, 2048):
                    if signature(f, start * block) in (b"BD", b"H+", b"HX"):
                        return start * block
    return 0


# ---------------------------------------------------------------- HFS


def extents(record: bytes) -> Extents:
    """Gives the three extents of an HFS extent record of 12 bytes."""
    return [struct.unpack(">HH", record[4 * i : 4 * i + 4]) for i in range(3)]


class File(NamedTuple):
    """A file in the catalog of an HFS volume. The script reads its forks
    only when it uses them."""

    hfs: "Hfs"
    type: bytes
    file_id: int
    data_extents: bytes
    data_length: int
    rsrc_extents: bytes
    rsrc_length: int

    def forks(self) -> tuple[bytes, bytes]:
        """Gives the data fork and the resource fork."""
        return (
            self.hfs.fork(self.data_extents, self.data_length, self.file_id, 0),
            self.hfs.fork(self.rsrc_extents, self.rsrc_length, self.file_id, 0xFF),
        )


class Hfs:
    """Reads an HFS volume (not HFS+) from a file."""

    def __init__(self, f: BinaryIO, base: int) -> None:
        self.f, self.base = f, base
        mdb = self.read(1024, 162)
        self.block: int = struct.unpack(">I", mdb[0x14:0x18])[0]
        self.first: int = struct.unpack(">H", mdb[0x1C:0x1E])[0] * 512
        # The extents overflow file has file ID 3. Its first three extents
        # are in the MDB, and it has no overflow extents itself.
        self.overflow: dict[tuple[int, int, int], Extents] = {}
        extents_tree = self.fork(
            mdb[0x86:0x92], struct.unpack(">I", mdb[0x82:0x86])[0], 3, 0
        )
        self.overflow = self.load_overflow(extents_tree)
        self.catalog = self.fork(
            mdb[0x96:0xA2], struct.unpack(">I", mdb[0x92:0x96])[0], 4, 0
        )

    def read(self, off: int, n: int) -> bytes:
        self.f.seek(self.base + off)
        return self.f.read(n)

    def fork(self, record: bytes, length: int, file_id: int, kind: int) -> bytes:
        """Reads a fork from the extents in its catalog record, then from the
        extents overflow file. `kind` is 0 for a data fork and 0xFF for a
        resource fork."""
        out = bytearray()
        runs: Extents | None = extents(record)
        start = 0
        while runs:
            for blk, cnt in runs:
                if cnt and len(out) < length:
                    out += self.read(self.first + blk * self.block, cnt * self.block)
            start += sum(c for _, c in runs)
            if len(out) >= length or file_id < 16:
                break
            runs = self.overflow.get((kind, file_id, start))
        return bytes(out[:length])

    @staticmethod
    def leaves(tree: bytes) -> Iterator[tuple[bytes, int]]:
        """Yields (node, record offset) for each record in the leaf nodes of
        a B-tree."""
        node = 512
        header = tree[14 : 14 + 106]
        leaf: int = struct.unpack(">I", header[10:14])[0]
        while leaf:
            n = tree[leaf * node : (leaf + 1) * node]
            count: int = struct.unpack(">H", n[10:12])[0]
            offsets: list[int] = [
                struct.unpack(">H", n[node - 2 * (i + 1) : node - 2 * i])[0]
                for i in range(count)
            ]
            for o in offsets:
                yield n, o
            leaf = struct.unpack(">I", n[0:4])[0]

    def load_overflow(self, tree: bytes) -> dict[tuple[int, int, int], Extents]:
        """Gives the extents in the extents overflow file, by (fork kind,
        file ID, start block)."""
        out: dict[tuple[int, int, int], Extents] = {}
        for n, o in self.leaves(tree) if tree else ():
            # The key: length, fork type, file ID, start block.
            kind = n[o + 1]
            file_id, start = struct.unpack(">IH", n[o + 2 : o + 8])
            out[(kind, file_id, start)] = extents(n[o + 8 : o + 20])
        return out

    def entries(self) -> Iterator[tuple[bytes, File | None]]:
        """Yields (name bytes, file) for each file and (name bytes, None) for
        each folder."""
        for n, o in self.leaves(self.catalog):
            key_len = n[o]
            if key_len == 0:
                continue  # A deleted record.
            name = n[o + 7 : o + 7 + n[o + 6]]
            rec = o + 1 + key_len + ((1 + key_len) & 1)
            kind = n[rec]
            if kind == 1:
                yield name, None
            elif kind == 2:
                yield name, File(
                    hfs=self,
                    type=n[rec + 4 : rec + 8],
                    file_id=struct.unpack(">I", n[rec + 0x14 : rec + 0x18])[0],
                    data_extents=n[rec + 0x4A : rec + 0x56],
                    data_length=struct.unpack(">I", n[rec + 0x1A : rec + 0x1E])[0],
                    rsrc_extents=n[rec + 0x56 : rec + 0x62],
                    rsrc_length=struct.unpack(">I", n[rec + 0x24 : rec + 0x28])[0],
                )


# ---------------------------------------------------------------- samples


def pascal(items: list[bytes]) -> bytes:
    """Joins strings as Pascal strings. It omits a string that is too long."""
    return b"".join(bytes([len(s)]) + s for s in items if len(s) < 256)


def styl_runs(res: Resources) -> str:
    """Gives the style runs of the `styl` resource: one line for each run,
    with the start byte and the font family ID."""
    styl = res.get((b"styl", 128))
    if not styl or len(styl) < 2:
        return ""
    lines: list[str] = []
    for j in range(struct.unpack(">H", styl[:2])[0]):
        e = styl[2 + 20 * j : 2 + 20 * j + 20]
        if len(e) < 10:
            break
        start, _, _, font = struct.unpack(">Ihhh", e[:10])
        lines.append("%d %d\n" % (start, font))
    return "".join(lines)


def read_pascal(data: bytes, i: int) -> bytes:
    """Gives the Pascal string at offset i: a length byte, then the bytes.
    Raises IndexError if the string goes past the end of data. A slice past
    the end gives fewer bytes and no error. Thus this function examines the
    end."""
    end = i + 1 + data[i]
    if end > len(data):
        raise IndexError("the string goes past the end of the resource")
    return data[i + 1 : end]


def strings(res: Resources) -> tuple[list[bytes], int]:
    """Gives the strings of each `STR ` and `STR#` resource, and the number
    of these resources that are damaged. A damaged resource gives only the
    complete strings before the damage."""
    out: list[bytes] = []
    damaged = 0
    for (rtype, _), data in sorted(res.items()):
        try:
            if rtype == b"STR ":
                out.append(read_pascal(data, 0))
            elif rtype == b"STR#":
                i = 2
                for _ in range(struct.unpack(">H", data[:2])[0]):
                    string = read_pascal(data, i)
                    out.append(string)
                    i += 1 + len(string)
        except (IndexError, struct.error):
            damaged += 1
    return out, damaged


class Samples:
    """The samples of one volume, and the number of problems. A problem is a
    damaged resource fork, a damaged string resource, or a file that the
    script cannot read. The script keeps the data before a problem, and the
    result line of the image gives the number of problems."""

    def __init__(self) -> None:
        self.names: list[bytes] = []
        self.docs: list[Document] = []
        self.strs: list[bytes] = []
        self.problems = 0

    def add_file(self, file_type: bytes, data: bytes, rsrc: bytes) -> None:
        res, complete = resources(rsrc)
        strs, damaged = strings(res)
        self.strs += strs
        self.problems += damaged + (0 if complete else 1)
        if file_type in TEXT_TYPES and data:
            self.docs.append((data, styl_runs(res)))

    def write(self, dest: str) -> None:
        os.makedirs(dest, exist_ok=True)
        if self.names:
            write_file(os.path.join(dest, "names.bin"), pascal(self.names))
        if self.strs:
            write_file(os.path.join(dest, "strings.bin"), pascal(self.strs))
        for k, (data, runs) in enumerate(self.docs):
            base = os.path.join(dest, "doc-%03d" % k)
            write_file(base + ".data", data)
            write_file(base + ".runs", runs.encode("ascii"))


def from_hfs(vol: str, base: int) -> Samples:
    """Takes the samples of an HFS volume."""
    samples = Samples()
    with open(vol, "rb") as f:
        hfs = Hfs(f, base)
        for name, file in hfs.entries():
            samples.names.append(name)
            if file is not None:
                samples.add_file(file.type, *file.forks())
    return samples


def finder_type(path: str) -> bytes | None:
    """Gives the file type from the Finder information of a file on a
    mounted volume, or None if the script cannot read it. A file with no
    Finder information has the type b"". macOS keeps no Finder information
    for a file if all its bytes are zero."""
    r = subprocess.run(
        ["xattr", "-px", "com.apple.FinderInfo", path], capture_output=True
    )
    if r.returncode == 0:
        return bytes.fromhex("".join(r.stdout.decode().split()))[:4]
    if b"No such xattr" in r.stderr:
        return b""
    return None


def from_hfs_plus(vol: str, work: str) -> Samples:
    """Attaches an HFS+ volume read-only and takes its documents and
    strings."""
    mnt = os.path.join(work, "mnt")
    os.makedirs(mnt, exist_ok=True)
    args = [
        "hdiutil",
        "attach",
        "-readonly",
        "-nobrowse",
        "-noautoopen",
        "-noverify",
        "-mountpoint",
        mnt,
        "-imagekey",
        "diskimage-class=CRawDiskImage",
        vol,
    ]
    if subprocess.run(args, capture_output=True).returncode != 0:
        raise RuntimeError("hdiutil cannot attach the HFS+ volume")
    samples = Samples()
    try:
        for dirpath, _, files in os.walk(mnt):
            for name in files:
                p = os.path.join(dirpath, name)
                file_type = finder_type(p)
                data = rsrc = b""
                try:
                    rsrc = read_file(os.path.join(p, "..namedfork", "rsrc"))
                    data = read_file(p) if file_type in TEXT_TYPES else b""
                except OSError:
                    file_type = None
                if file_type is None:
                    samples.problems += 1
                    continue
                samples.add_file(file_type, data, rsrc)
    finally:
        subprocess.run(["hdiutil", "detach", "-force", mnt], capture_output=True)
    return samples


def extract(job: Job) -> tuple[str, str]:
    """Extracts the samples of one installer image. Runs in a worker. Gives
    the path of the image and the result. An input/output error causes a new
    attempt, up to ATTEMPTS times."""
    result = extract_once(job)
    for _ in range(ATTEMPTS - 1):
        if "Input/output error" not in result:
            break
        result = extract_once(job)
    return job[0], result


def extract_once(job: Job) -> str:
    path, dest = job
    work = tempfile.mkdtemp(prefix="anthology-")
    try:
        vol = os.path.join(work, "volume")
        kind = volume(path, vol)
        if kind is None:
            return "skipped: not an image that this script knows"
        base = partition(vol)
        with open(vol, "rb") as f:
            sig = signature(f, base)
        if sig == b"BD":
            samples = from_hfs(vol, base)
        elif sig in (b"H+", b"HX"):
            samples = from_hfs_plus(vol, work)
        else:
            return "skipped: %s image with no HFS volume" % kind
        samples.write(dest)
        return "%s, %d documents, %d problems" % (
            kind,
            len(samples.docs),
            samples.problems,
        )
    except Exception as e:  # One bad image does not stop the others.
        return "failed: %s" % e
    finally:
        shutil.rmtree(work, ignore_errors=True)


# ---------------------------------------------------------------- discs


def attach(disc: str, mnt: str) -> None:
    """Attaches a disc read-only at `mnt`. Tries up to ATTEMPTS times."""
    args = [
        "hdiutil",
        "attach",
        "-readonly",
        "-nobrowse",
        "-noautoopen",
        "-noverify",
        "-mountpoint",
        mnt,
        disc,
    ]
    error = b""
    for _ in range(ATTEMPTS):
        r = subprocess.run(args, stdin=subprocess.DEVNULL, capture_output=True)
        if r.returncode == 0:
            return
        error = r.stderr
    raise RuntimeError(
        "hdiutil cannot attach %s: %s" % (disc, error.decode(errors="replace"))
    )


def jobs(mnt: str, out: str) -> Iterator[Job]:
    """Yields (image path, output folder) for each image in a real language
    folder. A folder of another disc is an alias file, not a folder."""
    releases = os.path.join(mnt, "Releases")
    for release in sorted(os.listdir(releases)):
        rdir = os.path.join(releases, release)
        # A release folder has a version, for example "7.5.3" or "Mac OS 8.1".
        # The script does not read "Utilities" or "Apple Spec".
        version = release.strip().removeprefix("Mac OS ")
        if not os.path.isdir(rdir) or not version[:1].isdigit():
            continue
        for lang in sorted(os.listdir(rdir)):
            ldir = os.path.join(rdir, lang)
            if not os.path.isdir(ldir):
                continue
            for dirpath, _, files in os.walk(ldir):
                for name in sorted(files):
                    if name == "Icon\r" or name.startswith("."):
                        continue
                    path = os.path.join(dirpath, name)
                    if os.path.getsize(path) == 0:
                        continue
                    sub = os.path.relpath(path, ldir)
                    yield path, os.path.join(out, release.strip(), lang.strip(), sub)


def main() -> None:
    if len(sys.argv) < 3:
        sys.exit(__doc__)
    out, discs = sys.argv[1], sys.argv[2:]
    for disc in discs:
        mnt = tempfile.mkdtemp(prefix="anthology-disc-")
        attach(disc, mnt)
        try:
            todo = list(jobs(mnt, out))
            print("%s: %d files" % (disc, len(todo)), flush=True)
            workers = REMOTE_WORKERS if disc.startswith("http") else LOCAL_WORKERS
            with concurrent.futures.ProcessPoolExecutor(workers) as pool:
                for path, result in pool.map(extract, todo):
                    print("  %s: %s" % (os.path.relpath(path, mnt), result), flush=True)
        finally:
            subprocess.run(["hdiutil", "detach", "-force", mnt], capture_output=True)
            os.rmdir(mnt)


if __name__ == "__main__":
    main()
