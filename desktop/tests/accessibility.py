"""Black-box Linux integration test. Run with bash scripts/test-accessibility.sh."""

import os
import subprocess
import sys
import time
from contextlib import ExitStack
from pathlib import Path
from tempfile import TemporaryDirectory

import dbus
import gi

gi.require_version("Atspi", "2.0")
from gi.repository.Atspi import Role, StateType

ACCESSIBLE = "org.a11y.atspi.Accessible"
ACTION = "org.a11y.atspi.Action"
TEXT = "org.a11y.atspi.Text"
ROOT = "/org/a11y/atspi/accessible/root"
LOGIN = b"login-a93j\nuser-k7xp\nnotes-b2yr"
DRAFT = "draft-a2vk-9qrs"
OVERSIZED = b"preview-h4zr\n" + b"middle-w8xn " * 1400 + b"tail-c5jq"
MARKERS = ("demo-only", "real-password", "alex@example", "fictional entry",
           "login-a93j", "user-k7xp", "notes-b2yr", "draft-a2vk", "9qrs",
           "preview-h4zr", "middle-w8xn", "tail-c5jq")


def verify_contents(path, expected):
    result = subprocess.run(["gpg", "--batch", "--decrypt", path],
                            stdout=subprocess.PIPE, check=True)
    if result.stdout != expected:
        raise AssertionError(f"Unexpected decrypted contents for {path.name}")


def plain(text):
    return text.replace("\u2068", "").replace("\u2069", "")


# Only plain, single-line Fluent messages; interactive names remain explicit.
def message(key):
    catalog = Path(__file__).resolve().parents[2] / "locales/en-US/main.ftl"
    for line in catalog.read_text().splitlines():
        if line.startswith(key + " = "):
            return line.split(" = ", 1)[1]
    raise AssertionError(f"Missing plain message: {key}")


def launch(stack, *args, **kwargs):
    process = stack.enter_context(subprocess.Popen(args, **kwargs))
    stack.callback(process.kill)
    return process


def start_accessibility(stack):
    # Give each scenario its own registry so it cannot see stale window nodes.
    daemon = launch(stack, "dbus-daemon", "--session", "--nofork", "--print-address=1",
                    stdout=subprocess.PIPE, text=True)
    os.environ["AT_SPI_BUS_ADDRESS"] = daemon.stdout.readline().strip()
    bus = dbus.bus.BusConnection(os.environ["AT_SPI_BUS_ADDRESS"])
    registry = launch(stack, "/usr/libexec/at-spi2-registryd")
    while not bus.name_has_owner("org.a11y.atspi.Registry"):
        if registry.poll() is not None:
            raise RuntimeError("AT-SPI registry failed to start")
        time.sleep(0.05)
    status = dbus.SessionBus().get_object("org.a11y.Bus", "/org/a11y/bus")
    status.Set("org.a11y.Status", "IsEnabled", dbus.Boolean(True),
               dbus_interface=dbus.PROPERTIES_IFACE)
    return bus


def snapshot(bus):
    # Read the wire properties directly: older libatspi clients can retain
    # stale children across AccessKit screen replacements.
    registry = bus.get_object("org.a11y.atspi.Registry", ROOT, introspect=False)
    pending = list(registry.GetChildren(dbus_interface=ACCESSIBLE))
    nodes = {}
    while pending:
        owner, path = pending.pop()
        obj = bus.get_object(owner, path, introspect=False)
        props = obj.GetAll(ACCESSIBLE, dbus_interface=dbus.PROPERTIES_IFACE)
        role = obj.GetRole(dbus_interface=ACCESSIBLE)
        name, description = props["Name"], props["Description"]
        fields = [name, description]
        if TEXT in obj.GetInterfaces(dbus_interface=ACCESSIBLE):
            text = obj.GetText(0, -1, dbus_interface=TEXT)
            if role == Role.PASSWORD_TEXT and text:
                raise AssertionError("Password field exported readable text")
            fields.append(text)
        if any(marker in value for value in map(plain, fields) for marker in MARKERS):
            raise AssertionError("Entry contents exposed through AT-SPI")
        nodes.setdefault((role, plain(name)), []).append((obj, plain(description)))
        pending.extend(obj.GetChildren(dbus_interface=ACCESSIBLE))
    return nodes


def exercise(bus, app, scenario, store=None):
    def wait_for(role, name=None, description=None, *, absent=None, actionable=False,
                 focused=False, after_focus=None):
        deadline = time.monotonic() + 6
        nodes = {}
        while time.monotonic() < deadline:
            if app.poll() is not None:
                raise AssertionError(f"Desktop exited with status {app.returncode}")
            try:
                nodes = snapshot(bus)
                matches = []
                for key, controls in nodes.items():
                    if role is not None and role != key[0]:
                        continue
                    if name is not None and name != key[1]:
                        continue
                    for obj, detail in controls:
                        if description is not None and detail != description:
                            continue
                        if actionable and ACTION not in obj.GetInterfaces(dbus_interface=ACCESSIBLE):
                            continue
                        if focused:
                            states = obj.GetState(dbus_interface=ACCESSIBLE)
                            if not states[0] & (1 << StateType.FOCUSED) or key == after_focus:
                                continue
                        matches.append((key, obj))
            except dbus.DBusException as error:
                # A redraw can retire an object between GetChildren and GetAll.
                if error.get_dbus_name() not in ("org.freedesktop.DBus.Error.UnknownObject",
                                                 "org.freedesktop.DBus.Error.UnknownInterface"):
                    raise
            else:
                if len(matches) > 1:
                    raise AssertionError(f"Ambiguous AT-SPI target: {role} {name}")
                if matches and absent not in nodes:
                    key, obj = matches[0]
                    if focused:
                        return key
                    return obj if actionable else nodes
            time.sleep(0.05)
        raise AssertionError(f"Timed out waiting for {role}: {name} {description or ''}; "
                             f"observed {len(nodes)} distinct nodes")

    def click(name, role=Role.PUSH_BUTTON):
        obj = wait_for(role, name, actionable=True)
        if not obj.DoAction(dbus.Int32(0), dbus_interface=ACTION):
            raise AssertionError(f"AT-SPI rejected click on {name}")

    if scenario == "onboarding":
        click("Initialize store")
        wait_for(Role.NOTIFICATION, message("gpg-recipient-required"))
        picker = "Choose from 10 GPG keys"
        click(picker)
        choice = "Demo key 2 <key2@example.invalid>"
        wait_for(Role.MENU_ITEM, choice, f"{2:040X}")
        click(choice, Role.MENU_ITEM)
        wait_for(Role.PUSH_BUTTON, picker, absent=(Role.MENU_ITEM, choice))
        click("Initialize store")
        wait_for(Role.STATUS_BAR, "No entries yet")
        click("Close window")
        return

    if scenario == "store":
        click("broken", Role.TREE_ITEM)
        click("Reveal")
        wait_for(Role.NOTIFICATION, message("error-decryption-failed"),
                 absent=(Role.PUSH_BUTTON, "Hide"))
        click("login", Role.TREE_ITEM)
        wait_for(Role.LANDMARK, "login")
        for action, folder, destination in [("Move", "work", "work/login"),
                                            ("Duplicate", "Root", "login")]:
            click(action)
            wait_for(Role.DIALOG, f"{action} entry")
            wait_for(Role.ENTRY, "DESTINATION PATH")
            click(folder, Role.LIST_ITEM)
            click(f"{action} entry")
            wait_for(Role.LANDMARK, destination)
            verify_contents(store / "work/login.gpg", LOGIN)
            if action == "Move" and (store / "login.gpg").exists():
                raise AssertionError("Move left the original on disk")
        verify_contents(store / "login.gpg", LOGIN)
        wait_for(Role.TREE_ITEM, "work/login")

        click("New entry")
        wait_for(Role.PUSH_BUTTON, "Generate & Save")
        click("Manual", Role.RADIO_BUTTON)
        wait_for(Role.PASSWORD_TEXT, "ENTRY CONTENTS")
        wait_for(Role.PUSH_BUTTON, "Encrypt & Save")
        click("Memorable phrase", Role.RADIO_BUTTON)
        wait_for(Role.SLIDER, "Memorable phrase word count")
        click("Pass default", Role.RADIO_BUTTON)
        wait_for(Role.PUSH_BUTTON, "Generate & Save", absent=(Role.PASSWORD_TEXT, "ENTRY CONTENTS"))
        click("Back")

        click("Reveal")
        wait_for(Role.STATUS_BAR, "Password visible")
        subprocess.run(["xdotool", "key", "ctrl+f"], check=True)
        focus = wait_for(Role.ENTRY, "Search names and paths", focused=True)
        visited = set()
        while focus != (Role.PASSWORD_TEXT, "ENTRY CONTENTS"):
            if focus in visited:
                raise AssertionError("Tab cycled without reaching the editor")
            visited.add(focus)
            subprocess.run(["xdotool", "key", "Tab"], check=True)
            focus = wait_for(None, focused=True, after_focus=focus)
        subprocess.run(["xdotool", "key", "ctrl+a", "type", DRAFT], check=True)
        wait_for(Role.STATUS_BAR, message("entry-unsaved-warning"))

        policy = store / ".gpg-id"
        recipient = policy.read_bytes()
        entry = store / "login.gpg"
        original = entry.read_bytes()
        policy.write_text("unavailable@example.invalid\n")
        click("Save")
        wait_for(Role.NOTIFICATION, message("error-recipient-unavailable"))
        if entry.read_bytes() != original:
            raise AssertionError("Failed save modified ciphertext")
        policy.write_bytes(recipient)
        click("Save")
        wait_for(Role.STATUS_BAR, message("entry-updated"), absent=(Role.PUSH_BUTTON, "Save"))
        verify_contents(entry, DRAFT.encode())
        verify_contents(store / "work/login.gpg", LOGIN)
        click("Hide")
        click("work/oversized", Role.TREE_ITEM)
        wait_for(Role.LANDMARK, "work/oversized")
        click("Reveal")
        wait_for(Role.STATUS_BAR, "Password visible", absent=(Role.PASSWORD_TEXT, "ENTRY CONTENTS"))
        click("Close window")
        return

    wait_for(Role.TREE_ITEM, "Development", "Collapsed")
    click("Development", Role.TREE_ITEM)
    wait_for(Role.TREE_ITEM, "Development", "Expanded")
    entry = "Development/gitlab.com"
    click(entry, Role.TREE_ITEM)
    wait_for(Role.LANDMARK, entry)
    wait_for(Role.STATUS_BAR, "Password hidden")
    click("Reveal")
    wait_for(Role.STATUS_BAR, "Password visible")
    click("QR code")
    wait_for(Role.IMAGE, "Password QR code")
    click("Cancel")
    click("Delete")
    # Confirm the alert identifies the selected entry, independent of title wording.
    wait_for(Role.PUSH_BUTTON, "Cancel")
    dialog = wait_for(Role.PUSH_BUTTON, "Delete")
    if not any(role == Role.ALERT and entry in name for role, name in dialog):
        raise AssertionError("Delete confirmation did not identify the selected entry")
    click("Cancel")
    click("Lock")
    locked = wait_for(Role.DIALOG, "Password store locked")
    if any(role in (Role.TREE_ITEM, Role.ENTRY, Role.LANDMARK) or entry in name
           for role, name in locked):
        raise AssertionError("Store data remained accessible after lock")
    click("Unlock")
    wait_for(Role.ENTRY, "Search names and paths")
    subprocess.run(["xdotool", "key", "ctrl+f", "type", "zznomatchzz"], check=True)
    wait_for(Role.STATUS_BAR, "No results")
    click("Close window")


def make_store(stack):
    root = Path(stack.enter_context(TemporaryDirectory()))
    keyring = root / "keys"
    keyring.mkdir(mode=0o700)
    (keyring / "gpg-agent.conf").write_text("disable-scdaemon\n")
    os.environ["GNUPGHOME"] = str(keyring)
    store = root / "fixture"
    (store / "work").mkdir(parents=True)
    email = "fixture@example.invalid"
    stack.callback(subprocess.run, ["gpgconf", "--homedir", keyring, "--kill", "gpg-agent"], check=True)
    (store / "broken.gpg").write_bytes(b"not ciphertext")
    subprocess.run(["gpg", "--batch", "--pinentry-mode", "loopback", "--passphrase", "",
                    "--quick-gen-key", email, "rsa2048", "encr", "1d"], check=True)
    (store / ".gpg-id").write_text(email + "\n")
    for name, content in [("login", LOGIN), ("work/oversized", OVERSIZED)]:
        subprocess.run(["gpg", "--batch", "--recipient", email, "--output", store / f"{name}.gpg",
                        "--encrypt"], input=content, check=True)
    return store


if __name__ == "__main__":
    for scenario in ("demo", "onboarding", "store"):
        with ExitStack() as stack:
            bus = start_accessibility(stack)
            store = make_store(stack) if scenario == "store" else None
            args = ["--store", store] if store else ["--demo" if scenario == "demo" else "--onboarding-demo"]
            app = launch(stack, sys.argv[1], *args)
            window_id = subprocess.check_output(["xdotool", "search", "--sync", "--onlyvisible",
                                                 "--pid", str(app.pid)], timeout=12).splitlines()[0]
            subprocess.run(["xdotool", "windowfocus", window_id], check=True)
            exercise(bus, app, scenario, store)
            if app.wait(timeout=5) != 0:
                raise AssertionError("Desktop did not exit cleanly")
            print(f"AT-SPI {scenario} integration passed")
