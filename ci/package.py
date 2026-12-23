# GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
"""Build the clients and an independently checked source archive from one tree."""
from pathlib import Path
import hashlib
import io
import os
import plistlib
import re
import stat
import struct
import subprocess
import sys
import tarfile
import tomllib
import zipfile

VERSION = tomllib.loads(Path("Cargo.toml").read_text())["package"]["version"]
# Builds 1 and 2 were released before the move to GitHub.
BUILD = str(2 + int(os.environ.get("GITHUB_RUN_NUMBER", "1")))
DIST = Path("dist")
PACKAGES = DIST / "packages"
WINDOWS = "KitDoctor-windows.zip"
LINUX = "KitDoctor-linux.tar.gz"
MAC = "KitDoctor-macos.zip"
SOURCE = "KitDoctor-source.zip"
NAMES = (WINDOWS, MAC, LINUX, SOURCE)
COMMON = {"README.md": "QUICKSTART.md", "demo/demo-recording.json": "demo/demo-recording.json",
          "demo/notes.chart": "demo/notes.chart", "LICENSE": "LICENSE", "NOTICE": "NOTICE",
          "THIRD_PARTY.txt": "THIRD_PARTY.txt"}
EXE = "KitDoctor.app/Contents/MacOS/KitDoctor"
PLIST = "KitDoctor.app/Contents/Info.plist"
SIGNATURE = "KitDoctor.app/Contents/_CodeSignature/CodeResources"
ARCHES = (("x64", 0x01000007), ("arm64", 0x0100000C))


def require(value, message):
    if not value:
        raise ValueError(message)


def source_files():
    """Only include reviewed paths. No Git history, user files or generated output."""
    paths = Path("ci/source.txt").read_text(encoding="utf8").splitlines()
    require(len(set(paths)) == len(paths) and paths, "Invalid source manifest")
    for name in paths:
        path = Path(name)
        require(re.fullmatch(r"[\w./-]+", name) and path.as_posix() == name and
                not path.is_absolute() and ".." not in path.parts and ".git" not in path.parts,
                "Unsafe source path")
        require(path.is_file() and not any(p.is_symlink() for p in (path, *path.parents)), name)
    if os.environ.get("GITHUB_ACTIONS"):
        tracked = subprocess.check_output(["git", "ls-files", "-z"]).decode().split("\0")[:-1]
        require(sorted(paths) == sorted(tracked), "Review tracked files and update ci/source.txt")
    return {name: name for name in paths}


def universal():
    # FAT_MAGIC, nfat_arch, then two big-endian fat_arch records.
    buf = bytearray(struct.pack(">II", 0xcafebabe, 2) + bytes(40))
    for i, (arch, cpu) in enumerate(ARCHES):
        data = (DIST / f"KitDoctor-{arch}").read_bytes()
        magic, actual, sub, kind = struct.unpack_from("<4I", data)
        require((magic, actual, kind) == (0xfeedfacf, cpu, 2), f"Expected a {arch} executable")
        buf.extend(bytes((-len(buf)) % 16384))
        struct.pack_into(">5I", buf, 8+20*i, cpu, sub, len(buf), len(data), 14)
        buf.extend(data)
    return buf


def mac_app(signer):
    contents = DIST / "KitDoctor.app/Contents"
    (contents / "MacOS").mkdir(parents=True, exist_ok=True)
    (contents / "Resources").mkdir(exist_ok=True)
    (DIST / EXE).write_bytes(universal())
    (DIST / EXE).chmod(0o755)
    info = dict(CFBundleDisplayName="KitDoctor", CFBundleName="KitDoctor",
                CFBundleIdentifier="io.gitlab.kitdoctor.desktop", CFBundleExecutable="KitDoctor",
                CFBundlePackageType="APPL", CFBundleInfoDictionaryVersion="6.0",
                CFBundleShortVersionString=VERSION, CFBundleVersion=BUILD,
                LSMinimumSystemVersion="12.0", NSHighResolutionCapable=True,
                NSPrincipalClass="NSApplication", NSHumanReadableCopyright="KitDoctor")
    (DIST / PLIST).write_bytes(plistlib.dumps(info))
    # Ad hoc integrity signature for Apple Silicon. No developer identity or notarization.
    subprocess.run([signer, "sign", str(contents.parent)], check=True)
    return {key: DIST / key for key in (EXE, PLIST, SIGNATURE)}


def pack(name, files):
    if name != SOURCE:
        files = {**files, **COMMON}
    if name == LINUX:
        with tarfile.open(PACKAGES / name, "w:gz") as bundle:
            for key, source in files.items():
                data = Path(source).read_bytes()
                item = tarfile.TarInfo("KitDoctor/" + key)
                item.mode = 0o755 if key == "KitDoctor" else 0o644
                item.size = len(data)
                bundle.addfile(item, io.BytesIO(data))
    else:
        with zipfile.ZipFile(PACKAGES / name, "w") as bundle:
            for key, source in files.items():
                item = zipfile.ZipInfo("KitDoctor/" + key)
                item.create_system = 3
                mode = 0o755 if key == EXE else 0o644
                item.external_attr = (stat.S_IFREG | mode) << 16
                bundle.writestr(item, Path(source).read_bytes(), zipfile.ZIP_DEFLATED)


def check_adhoc(image, start, bundle):
    # Ad hoc signatures have no certificate chain or CMS signer. Check every
    # executable page and both sealed bundle files against the CodeDirectory.
    _, _, count = struct.unpack_from(">3I", image, start)
    records = dict(struct.iter_unpack(">2I", image[start+12:start+12+8*count]))
    base = start + records[0]
    magic, _, _, flags, hashes_at, _, special, slots, limit = struct.unpack_from(">9I", image, base)
    width, algorithm, _, power = struct.unpack_from("4B", image, base+36)
    require(magic == 0xfade0c02 and flags & 2 and special >= 3, "Expected ad hoc signature")
    require((width, algorithm) == (32, 2) and limit == start and 0 < power < 24, "Unexpected code directory")
    step = 1 << power
    require(slots == (limit + step - 1) // step, "Page count mismatch")
    def check(index, payload):
        pos = base + hashes_at + index * width
        require(image[pos:pos+width] == hashlib.sha256(payload).digest(), f"Bad signature slot {index}")
    for index in range(slots):
        check(index, image[index*step:min((index+1)*step, limit)])
    check(-1, bundle.read("KitDoctor/" + PLIST))
    check(-3, bundle.read("KitDoctor/" + SIGNATURE))


def check_display_imports(image):
    """Check actual two-level Mach-O imports, independent of the link definitions."""
    expected = {
        b"_CGDisplayCreateUUIDFromDisplayID": "ColorSync",
        b"_CGDisplayGetDisplayIDFromUUID": "ColorSync",
        b"_CGShieldingWindowLevel": "CoreGraphics",
    }
    # The upper byte of n_desc in an undefined nlist_64 is a one-based
    # ordinal into the load commands for imported libraries.
    libraries = [None]
    cmd = 32
    symbols = None
    for _ in range(struct.unpack_from("<I", image, 16)[0]):
        typ, length = struct.unpack_from("<II", image, cmd)
        if typ in (0xC, 0x80000018, 0x8000001F, 0x80000023, 0x20):
            path = struct.unpack_from("<I", image, cmd + 8)[0]
            libraries.append(image[cmd+path:cmd+length].split(b"\0", 1)[0].decode())
        elif typ == 2:  # LC_SYMTAB
            symbols = struct.unpack_from("<4I", image, cmd+8)
        cmd += length
    require(symbols, "Missing macOS import table")
    start, count, strings, _ = symbols
    matched = set()
    for i in range(count):
        index, typ, _, desc = struct.unpack_from("<IBBH", image, start+16*i)
        if typ != 1:  # N_UNDF | N_EXT
            continue
        name = image[strings+index:image.index(b"\0", strings+index)]
        if name in expected:
            framework = expected[name]
            ordinal = desc >> 8
            require(0 < ordinal < len(libraries), f"Unbound Mac import {name!r}")
            path = f"/System/Library/Frameworks/{framework}.framework/Versions/A/{framework}"
            require(libraries[ordinal] == path, f"{name!r} linked to {libraries[ordinal]}, expected {path}")
            matched.add(name)
    require(matched == expected.keys(), "Missing macOS display imports")


def validate(name):
    if name == SOURCE:
        files = source_files()
        require(not (PACKAGES / name).is_symlink(), "Invalid source archive")
        with zipfile.ZipFile(PACKAGES / name) as bundle:
            require(not bundle.comment and len(bundle.infolist()) == len(files), "Unexpected source content")
            for key, src in files.items():
                item = bundle.getinfo("KitDoctor/" + key)
                require(stat.S_ISREG(item.external_attr >> 16) and not item.extra and not item.comment, key)
                require(bundle.read(item) == Path(src).read_bytes(), key)
        return
    paths = {WINDOWS: ["KitDoctor.exe"], LINUX: ["KitDoctor"], MAC: [EXE, PLIST, SIGNATURE]}[name]
    expected = sorted("KitDoctor/" + p for p in [*paths, *COMMON])
    executable = "KitDoctor/" + paths[0]
    package = PACKAGES / name
    require(not package.is_symlink(), "Invalid package")
    if name == LINUX:
        with tarfile.open(package, "r:gz") as bundle:
            require(sorted(bundle.getnames()) == expected, "Unexpected Linux files")
            require(all(f.isfile() and f.size for f in bundle), "Missing Linux files")
            require(bundle.getmember(executable).mode == 0o755, "Missing execute bit")
            data = bundle.extractfile(executable).read()
            require(data[:6] == b"\x7fELF\x02\x01" and data[18:20] == b"\x3e\x00", "Expected x64 ELF")
            for key, src in COMMON.items():
                require(bundle.extractfile("KitDoctor/" + key).read() == Path(src).read_bytes(), key)
        return
    with zipfile.ZipFile(package) as bundle:
        require(sorted(bundle.namelist()) == expected and bundle.testzip() is None, "Unexpected ZIP content")
        require(all(f.file_size and stat.S_ISREG(f.external_attr >> 16) for f in bundle.infolist()), "Invalid entry")
        for key, src in COMMON.items():
            require(bundle.read("KitDoctor/" + key) == Path(src).read_bytes(), key)
        data = bundle.read(executable)
        if name == WINDOWS:
            off = struct.unpack_from("<I", data, 60)[0]
            require(data[:2] == b"MZ" and data[off:off+6] == b"PE\0\0\x64\x86", "Expected x64 Windows PE")
            return
        require(bundle.getinfo(executable).external_attr >> 16 & 0o111, "Mac binary lost execute bit")
        info = plistlib.loads(bundle.read("KitDoctor/" + PLIST))
        require(info["CFBundleShortVersionString"] == VERSION and info["CFBundleVersion"] == BUILD
                and info["CFBundleExecutable"] == "KitDoctor" and info["LSMinimumSystemVersion"] == "12.0",
                "Mac app metadata")
        require(struct.unpack_from(">II", data) == (0xcafebabe, 2), "Expected universal binary")
        found = set()
        for i in range(2):
            cpu, _, offset, size, align = struct.unpack_from(">5I", data, 8 + i*20)
            require(align <= 30 and offset % (1 << align) == 0 and offset + size <= len(data), "Invalid Mach-O layout")
            magic, actual, _, kind, count = struct.unpack_from("<5I", data, offset)
            require((magic,actual,kind)==(0xfeedfacf,cpu,2), "Wrong Mac CPU type")
            found.add(cpu)
            image = data[offset:offset+size]
            check_display_imports(image)
            cmd = offset + 32
            signed = False
            for _ in range(count):
                typ, length = struct.unpack_from("<II", data, cmd)
                if typ == 0x1d:
                    start, n = struct.unpack_from("<II", data, cmd+8)
                    signed = start+n <= size and data[offset+start:offset+start+4] == bytes.fromhex("fade0cc0")
                    require(signed, "Invalid Mac signature")
                    check_adhoc(image, start, bundle)
                cmd += length
            require(signed, "Missing embedded signature")
        require(found == {cpu for _, cpu in ARCHES}, "Need Apple Silicon and Intel")


def hashes():
    return "".join(hashlib.sha256((PACKAGES / name).read_bytes()).hexdigest() + "  " + name + "\n" for name in NAMES)


if __name__ == "__main__":
    PACKAGES.mkdir(parents=True, exist_ok=True)
    pack(WINDOWS, {"KitDoctor.exe": DIST / "KitDoctor.exe"})
    pack(MAC, mac_app(sys.argv[1]))
    pack(LINUX, {"KitDoctor": DIST / "KitDoctor-linux"})
    pack(SOURCE, source_files())
    for filename in NAMES:
        validate(filename)
    (PACKAGES / "SHA256SUMS").write_bytes(hashes().encode())
    print(hashes())
