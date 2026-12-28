#!/usr/bin/env python3
"""Play the sound of a live session.

    player.py DIR            play blocks from DIR/audio
    player.py DIR --record F write them to a WAV file at playing speed instead
    player.py --choose       pick the output device for running and later sessions

The guest is untrusted: it sends only a sample format and samples, both checked
here. A block is three little-endian 32-bit numbers (rate, channels, bytes), then
16-bit samples. Files that appear in DIR are requests from the window: pick-audio
opens a list of output devices, volume-down and volume-up change the volume.
"""
import array, ctypes, fcntl, os, re, select, struct, subprocess, sys, time, wave

HEADER = struct.Struct("<III")
LONGEST = 1 << 16
CONFIG = os.path.join(os.environ.get("XDG_CONFIG_HOME") or os.path.expanduser("~/.config"), "droidbridge")
CHOICE = os.path.join(CONFIG, "audio-device")
VOLUME = os.path.join(CONFIG, "audio-volume")
QUIET = 20  # Percent of full volume, until the user changes it.
LATENCY = 0.05  # Seconds of sound the server keeps ready.


def log(text):
    print(text, file=sys.stderr, flush=True)


class Format(ctypes.Structure):
    _fields_ = [("format", ctypes.c_int), ("rate", ctypes.c_uint32), ("channels", ctypes.c_uint8)]


class Buffering(ctypes.Structure):
    _fields_ = [(n, ctypes.c_uint32) for n in ("maxlength", "tlength", "prebuf", "minreq", "fragsize")]


class Speaker:
    """A PulseAudio or PipeWire stream. An empty device follows the system's default."""

    def __init__(self):
        self.lib = ctypes.CDLL("libpulse-simple.so.0")
        self.lib.pa_simple_new.restype = ctypes.c_void_p
        self.lib.pa_simple_new.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_char_p,
                                           ctypes.POINTER(Format), ctypes.c_void_p, ctypes.POINTER(Buffering), ctypes.POINTER(ctypes.c_int)]
        self.lib.pa_simple_write.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_int)]
        self.lib.pa_simple_free.argtypes = [ctypes.c_void_p]
        self.stream, self.key, self.retry = None, None, 0

    def close(self):
        if self.stream:
            self.lib.pa_simple_free(self.stream)
        self.stream = None

    def open(self, rate, channels, device):
        size = int(rate * LATENCY) * channels * 2
        keep = 0xFFFFFFFF
        for name in dict.fromkeys((device, "")):
            error = ctypes.c_int()
            self.stream = self.lib.pa_simple_new(None, b"Among Us", 1, name.encode() or None, b"Game",
                                                 Format(3, rate, channels), None, Buffering(keep, size, keep, keep, keep), error)
            if self.stream:
                log(f"playing {rate} Hz, {channels} channels on {name or 'the default device'}")
                return
            log(f"cannot open {name or 'the default device'}: error {error.value}")
        self.retry = time.monotonic() + 2

    def play(self, rate, channels, data, device):
        if self.key != (rate, channels, device):
            self.close()
            self.key, self.retry = (rate, channels, device), 0
        if not self.stream and time.monotonic() >= self.retry:
            self.open(rate, channels, device)
        if not self.stream:
            time.sleep(len(data) / (rate * channels * 2))
        elif self.lib.pa_simple_write(self.stream, data, len(data), None) < 0:
            log("the audio server ended the stream")
            self.close()


class Recorder:
    def __init__(self, path):
        self.path, self.file, self.due = path, None, 0

    def play(self, rate, channels, data, _):
        if not self.file:
            self.file = wave.open(self.path, "wb")
            self.file.setparams((channels, 2, rate, 0, "NONE", ""))
        self.file.writeframes(data)
        self.due = max(self.due, time.monotonic() - LATENCY) + len(data) / (rate * channels * 2)
        time.sleep(max(0, self.due - time.monotonic()))


def devices():
    """Output devices as (name, description), in the server's order."""
    text = subprocess.run(["pactl", "list", "sinks"], capture_output=True, timeout=5, check=True,
                          env={**os.environ, "LC_ALL": "C.UTF-8"}).stdout.decode(errors="replace")
    return re.findall(r"^\tName: (.+)\n\tDescription: (.*)$", text, re.M)


def setting(path):
    try:
        with open(path) as file:
            return file.read(500).strip()
    except (OSError, ValueError):
        return ""


def save(path, value):
    os.makedirs(CONFIG, exist_ok=True)
    with open(path + ".new", "w") as file:
        file.write(value + "\n")
    os.replace(path + ".new", path)


def volume():
    text = setting(VOLUME)
    return min(int(text), 100) if re.fullmatch("[0-9]{1,3}", text) else QUIET


def scale(data, percent):
    # Squared, because hearing is not linear.
    gain = (percent / 100) ** 2
    return data if percent == 100 else array.array("h", [int(v * gain) for v in array.array("h", data)]).tobytes()


def requested(path):
    if not os.path.lexists(path):
        return False
    os.unlink(path)
    return True


def choose():
    """Open the list. Returns the running dialog, whose output is the choice."""
    now = setting(CHOICE)
    rows = [("default", "System default")] + devices()
    if now not in [name for name, _ in rows]:
        now = "default"
    cells = [cell for name, label in rows for cell in ("TRUE" if name == now else "FALSE", name, label)]
    return subprocess.Popen(["zenity", "--list", "--radiolist", "--title=Among Us sound", "--text=Play the game's sound on:",
                             "--column=", "--column=Name", "--column=Device", "--hide-column=2", "--print-column=2",
                             "--width=480", "--height=460", "--", *cells], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)


def finish(dialog):
    name = dialog.stdout.read().strip()
    if dialog.wait() == 0 and name:
        save(CHOICE, "" if name == "default" else name)


def main():
    if sys.argv[1:] == ["--choose"]:
        finish(choose())
        return
    where = sys.argv[1]
    output = Recorder(sys.argv[3]) if sys.argv[2:3] == ["--record"] else Speaker()
    pipe = os.open(os.path.join(where, "audio"), os.O_RDWR | os.O_NONBLOCK | os.O_CLOEXEC)
    fcntl.fcntl(pipe, fcntl.F_SETPIPE_SZ, 8192)  # A short queue keeps the delay short.
    pick = os.path.join(where, "pick-audio")
    dialog, checked, data = None, float("-inf"), b""
    while True:
        if time.monotonic() - checked > 0.1:
            checked = time.monotonic()
            device, level = setting(CHOICE), volume()
            step = 5 * (requested(os.path.join(where, "volume-up")) - requested(os.path.join(where, "volume-down")))
            if step:
                level = max(0, min(100, level + step))
                save(VOLUME, str(level))
                log(f"volume {level}%")
            if requested(pick):
                try:
                    dialog = dialog or choose()
                except (OSError, subprocess.SubprocessError) as error:
                    log(f"cannot list devices: {error}")
            if dialog and dialog.poll() is not None:
                finish(dialog)
                dialog = None
        if not select.select([pipe], [], [], 0.2)[0]:
            continue
        data += os.read(pipe, LONGEST)
        while len(data) >= HEADER.size:
            rate, channels, size = HEADER.unpack_from(data)
            if not (8000 <= rate <= 192000 and 1 <= channels <= 8 and 0 < size <= LONGEST and size % (2 * channels) == 0):
                sys.exit("bad audio block")
            if len(data) < HEADER.size + size:
                break
            output.play(rate, channels, scale(data[HEADER.size:HEADER.size + size], level), device)
            data = data[HEADER.size + size:]


if __name__ == "__main__":
    main()
