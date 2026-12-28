#!/usr/bin/env python3
"""Own a verified fixture's two dedicated anonymous asset channels on Linux."""

import fcntl
import os
import selectors
import signal
import stat
import subprocess
import sys
import time


READY = b"DDB signed asset service ready\n"
HELLO_SECONDS = 20
# A live session (DDB_LIVE) runs until its window is closed.
SESSION_SECONDS = 24 * 3600 if os.environ.get("DDB_LIVE") else 55
FRAME_LIMIT = 8192


def inherited_exec(argv):
    split = argv.index("--")
    sources = [int(fd) for fd in argv[:split]]
    if len(sources) != 4 or len(set(sources)) != 4 or any(fd < 16 for fd in sources):
        raise ValueError("expected exactly four owned source pipe descriptors")
    for index, source in enumerate(sources, 3):
        if not stat.S_ISFIFO(os.fstat(source).st_mode):
            raise ValueError("transport source was not an anonymous pipe")
        os.dup2(source, index, inheritable=True)
    for fd in sources:
        os.close(fd)
    command = argv[split + 1 :]
    if not command:
        raise ValueError("missing fixture command")
    os.execvp(command[0], command)


def spawn(command, pipe_fds, **kwargs):
    copies = []
    try:
        for fd in pipe_fds:
            copies.append(fcntl.fcntl(fd, fcntl.F_DUPFD_CLOEXEC, 16))
        return subprocess.Popen(
            [sys.executable, "-I", __file__, "--map-fds", *map(str, copies), "--", *command],
            close_fds=True,
            pass_fds=tuple(copies),
            start_new_session=True,
            **kwargs,
        )
    finally:
        for fd in copies:
            os.close(fd)


def collect(stream, length, seconds, *, fixed_prefix=False):
    deadline = time.monotonic() + seconds
    output = bytearray()
    with selectors.DefaultSelector() as keys:
        fd = stream.fileno()
        keys.register(fd, selectors.EVENT_READ)
        while True:
            after = deadline - time.monotonic()
            if after <= 0 or not keys.select(after):
                raise TimeoutError("fixture transport timed out")
            chunk = os.read(fd, min(8192, length + 1 - len(output)))
            if not chunk:
                return bytes(output)
            output.extend(chunk)
            if len(output) > length:
                raise ValueError("fixture output exceeds protocol limit")
            if fixed_prefix and (b"\n" in output or len(output) == length):
                return bytes(output)


def stop(process):
    if process is None or process.poll() is not None:
        return
    for sig in (signal.SIGTERM, signal.SIGKILL):
        try:
            os.killpg(process.pid, sig)
        except ProcessLookupError:
            pass
        try:
            process.wait(timeout=2)
            return
        except subprocess.TimeoutExpired:
            continue
    raise TimeoutError("fixture process did not terminate")


def run(broker_command, supervisor_command):
    endpoints = set()
    broker = supervisor = None

    def pipe():
        ends = os.pipe2(os.O_CLOEXEC)
        endpoints.update(ends)
        return ends

    def release(fds):
        for fd in fds:
            if fd in endpoints:
                endpoints.remove(fd)
                os.close(fd)

    try:
        java_in, java_request = pipe()
        java_response, java_out = pipe()
        native_in, native_request = pipe()
        native_response, native_out = pipe()
        service_fds = (java_in, java_out, native_in, native_out)
        application_fds = (java_request, java_response, native_request, native_response)
        broker = spawn(broker_command, service_fds, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        release(service_fds)
        with broker.stdout:
            ready = collect(broker.stdout, len(READY), HELLO_SECONDS, fixed_prefix=True)
            if ready != READY:
                raise RuntimeError("verified asset service did not become ready")
            supervisor = spawn(supervisor_command, application_fds, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE)
            release(application_fds)
            with supervisor.stdout:
                start = time.monotonic()
                frame = collect(supervisor.stdout, FRAME_LIMIT, SESSION_SECONDS)
                status = supervisor.wait(timeout=max(1, SESSION_SECONDS - (time.monotonic() - start)))
            if status:
                return status if status > 0 else 128 - status
            # No successful frame output before the trusted broker closes its
            # reader processes and returns with a clean status.
            broker.stdin.close()
            broker_status = broker.wait(timeout=8)
            if broker_status:
                raise RuntimeError("verified asset service did not stop cleanly")
            sys.stdout.buffer.write(frame)
            return 0
    finally:
        release(tuple(endpoints))
        try:
            stop(supervisor)
        finally:
            if broker is not None:
                if broker.stdin and not broker.stdin.closed:
                    broker.stdin.close()
                try:
                    broker.wait(timeout=8)
                except subprocess.TimeoutExpired:
                    stop(broker)


def main(argv):
    if argv and argv[0] == "--map-fds":
        inherited_exec(argv[1:])
        raise AssertionError("exec returned")
    if not argv or argv[0] != "--broker" or argv.count("--supervisor") != 1:
        raise ValueError("expected --broker COMMAND ... --supervisor COMMAND ...")
    split = argv.index("--supervisor")
    if split < 2 or split == len(argv) - 1:
        raise ValueError("missing broker or supervisor command")
    return run(argv[1:split], argv[split + 1 :])


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except (OSError, RuntimeError, ValueError, subprocess.TimeoutExpired) as failure:
        print("DDB signed asset fixture:", failure, file=sys.stderr)
        sys.exit(1)
