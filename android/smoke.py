"""Run against a fresh Android emulator with the signed APK installed."""

import re
import subprocess
import time
import wave
from pathlib import Path
from xml.etree import ElementTree

APP = "io.github.veki34715create.stillwave"


def adb(*args):
    return subprocess.check_output(["adb", *map(str, args)])


def shell(*args):
    return adb("shell", *args).decode()


def snap(name):
    Path(name + ".png").write_bytes(adb("exec-out", "screencap", "-p"))


def tree():
    result = shell("uiautomator", "dump", "/sdcard/test.xml")
    if "dumped" not in result.lower():
        return []
    text = adb("exec-out", "cat", "/sdcard/test.xml")
    try:
        nodes = list(ElementTree.fromstring(text).iter("node"))
    except ElementTree.ParseError:
        return []
    Path("screen.xml").write_bytes(text)
    return nodes


def find(label, tap=True, tries=5, hold=False):
    for _ in range(tries):
        items = tree()
        if any("Pixel Launcher isn't responding" in x.get("text", "") for x in items):
            for x in items:
                if x.get("text") == "Close app":
                    l, t, r, b = map(int, re.findall(r"\d+", x.get("bounds")))
                    shell("input", "tap", (l + r) // 2, (t + b) // 2)
                    time.sleep(2)
                    break
            continue
        for item in sorted(
            items, key=lambda x: label.casefold() not in x.get("text", "").casefold()
        ):
            if label in ("Select", "Open", "Play") and label.casefold() not in {
                item.get(k, "").strip().casefold() for k in ("text", "content-desc")
            }:
                continue
            if (
                label.casefold()
                in (
                    item.get("text", "") + " " + item.get("content-desc", "")
                ).casefold()
            ):
                if tap:
                    x, y, r, b = map(int, re.findall(r"\d+", item.get("bounds")))
                    center = ((x + r) // 2, (y + b) // 2)
                    if hold:
                        shell("input", "swipe", *center, *center, 900)
                    else:
                        shell("input", "tap", *center)
                    time.sleep(0.8)
                print("Found", label, flush=True)
                return True
        time.sleep(1)
    print(
        [
            x.get("text") or x.get("content-desc")
            for x in items
            if x.get("text") or x.get("content-desc")
        ][:35],
        flush=True,
    )
    return False


def check_dismissal():
    for _ in range(6):
        items = tree()
        labels = " ".join(
            x.get("text", "") + " " + x.get("content-desc", "") for x in items
        )
        if (
            "Add music" in labels
            and "On this phone" in labels
            and "Dismiss GitHub prompt" not in labels
            and "Enjoying Stillwave" not in labels
        ):
            print("Loaded home without prompt", flush=True)
            return
        time.sleep(1)
    raise AssertionError(labels)


def launch():
    shell("am", "start", "-W", "-n", APP + "/.MainActivity")
    time.sleep(5)


try:
    with wave.open("Silence.wav", "wb") as w:
        w.setparams((1, 2, 16000, 0, "NONE", ""))
        w.writeframes(bytes(32000 * 120))
    adb("push", "Silence.wav", "/sdcard/Download/Silence.wav")
    shell(
        "am",
        "broadcast",
        "-a",
        "android.intent.action.MEDIA_SCANNER_SCAN_FILE",
        "-d",
        "file:///sdcard/Download/Silence.wav",
    )
    launch()
    snap("home")
    assert find("Dismiss GitHub prompt", tries=9)
    check_dismissal()
    shell("am", "force-stop", APP)
    launch()
    assert find("Add music", False)
    check_dismissal()
    snap("dismissed")
    assert find("Follow YouTube")
    assert find("Open notification access", False)
    listener = APP + "/.Follow"
    shell("cmd", "notification", "allow_listener", listener)
    try:
        assert find("Waiting for a song", False)
        snap("follow")
    finally:
        shell("cmd", "notification", "disallow_listener", listener)
    assert find("Open notification access", False)
    shell("input", "keyevent", 4)
    assert find("Add music")
    snap("picker")
    if not find("Silence", False, tries=2):
        assert find("Show roots")
        assert find("Downloads")
    assert find("Silence", hold=True)
    snap("selected")
    if not find("Select", tries=2):
        assert find("Open")
    time.sleep(2)
    snap("imported")
    assert find("Silence", False)
    assert find("Play")
    time.sleep(2)
    snap("library")
    assert find("Play or pause", False)
    shell("input", "keyevent", 3)
    time.sleep(3)
    status = shell("dumpsys", "media_session")
    print(
        [x for x in status.splitlines() if APP in x or "state=PlaybackState" in x],
        flush=True,
    )
    assert APP in status and ("state=3" in status or "PLAYING" in status)
    launch()
    snap("restored")
    print(
        "Signed APK: install, prompt dismissal, import and background playback passed"
    )
finally:
    snap("final")
