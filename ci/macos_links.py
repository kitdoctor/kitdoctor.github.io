# GPL-3.0-only. See NOTICE for KitDoctor attribution terms under section 7.
"""Prepare link-only definitions for rust-lld. No headers, SDK or Apple binaries are redistributed."""
from pathlib import Path
import hashlib
import re
import sys
import tarfile

# Additional imports used by midir, glutin, winit and objc2. Keep strict linking:
# new imports must be checked against their owning framework before being added.
EXTRA = {
    "CoreMIDI": """MIDIObjectGetStringProperty kMIDIPropertyDisplayName MIDIPacketListAdd
        MIDIPacketListInit MIDIPortDispose MIDIEndpointDispose MIDIPortConnectSource
        MIDISend MIDIReceived MIDIClientCreate MIDIOutputPortCreate MIDIInputPortCreateWithBlock
        MIDIGetSource MIDIGetNumberOfSources MIDIGetDestination MIDIGetNumberOfDestinations""",
    "CoreAudio": "AudioConvertHostTimeToNanos AudioGetCurrentHostTime",
    "OpenGL": "CGLErrorString CGLSetParameter",
    # https://developer.apple.com/documentation/colorsync/color-devices
    "ColorSync": "CGDisplayGetDisplayIDFromUUID CGDisplayCreateUUIDFromDisplayID",
    "CoreGraphics": "CGSMainConnectionID CGSSetWindowBackgroundBlurRadius",
    "CoreVideo": """CVDisplayLinkRelease CVDisplayLinkGetNominalOutputVideoRefreshPeriod
        CVDisplayLinkCreateWithCGDisplay""",
    "Carbon": """LMGetKbdType UCKeyTranslate TISGetInputSourceProperty
        kTISPropertyUnicodeKeyLayoutData TISCopyCurrentKeyboardLayoutInputSource""",
    "CoreFoundation": "CFRunLoopPerformBlock",
    "Foundation": "NSKeyValueChangeNewKey NSKeyValueChangeOldKey",
    "AppKit": """NSDeviceRGBColorSpace NSFilenamesPboardType NSAppearanceNameAqua
        NSViewFrameDidChangeNotification""",
    "libobjc": "method_setImplementation",
    "ApplicationServices": "",
}
ROOT = Path(sys.argv[1])
ARCHIVE = Path(sys.argv[2])
if hashlib.sha256(ARCHIVE.read_bytes()).hexdigest() != "1906ef16b8d24d1c8cc85cacf0389ebea90e3a4e7a8a46b027cce5da35b1264c":
    raise SystemExit("Unexpected cross-sysroot 0.7.2 archive")
lib = ROOT / "usr/lib"
lib.mkdir(parents=True, exist_ok=True)
targets = "[ x86_64-macos, arm64-macos ]"
with tarfile.open(ARCHIVE) as src:
    def read(name):
        return src.extractfile("cross-sysroot-0.7.2/data/" + name).read().decode()
    system = re.sub(r",\s*arm64e\.x1-(macos|maccatalyst)", "", read("libSystem.tbd"))
    for name in ("System", "c", "m", "pthread", "dl", "resolv"):
        (lib / f"lib{name}.tbd").write_text(system)
    (ROOT / "SDKSettings.json").write_text(read("SDKSettings.json"))
    for name in [*EXTRA, "UniformTypeIdentifiers", "libiconv"]:
        dest = lib if name.startswith("lib") else ROOT / f"System/Library/Frameworks/{name}.framework"
        dest.mkdir(parents=True, exist_ok=True)
        if name in ("CoreMIDI", "OpenGL", "Carbon", "CoreVideo", "ApplicationServices", "ColorSync"):
            body = f"""--- !tapi-tbd
tbd-version: 4
targets: {targets}
install-name: '/System/Library/Frameworks/{name}.framework/Versions/A/{name}'
"""
            if EXTRA[name]:
                body += "exports:\n"
        else:
            body = read(name + ".tbd").split("...")[0].rstrip() + "\n"
            if name == "AppKit":
                # Also present in CoreGraphics. Avoid picking the first library by link order.
                body = body.replace("_CGShieldingWindowLevel,", "")
        if EXTRA.get(name):
            symbols = ", ".join("_" + sym for sym in EXTRA[name].split())
            body += f"  - targets: {targets}\n    symbols: [ {symbols} ]\n"
        (dest / f"{name}.tbd").write_text(body + "...\n")
