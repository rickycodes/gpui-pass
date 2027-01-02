"""Black-box Linux integration test. Run with bash scripts/test-accessibility.sh."""

import os
import subprocess
import sys
import time
from contextlib import ExitStack, closing
from pathlib import Path
from tempfile import TemporaryDirectory

import dbus
import gi
from Xlib import X, Xatom, display

gi.require_version("Atspi", "2.0")
from gi.repository.Atspi import Role, StateType

ACCESSIBLE = "org.a11y.atspi.Accessible"
ACTION = "org.a11y.atspi.Action"
TEXT = "org.a11y.atspi.Text"
ROOT = "/org/a11y/atspi/accessible/root"


def launch(stack, *args, **kwargs):
    process = stack.enter_context(subprocess.Popen(args, **kwargs))
    stack.callback(process.kill)
    return process


def start_accessibility(stack):
    # A separate bus avoids the desktop's AT-SPI cache and works without a
    # systemd user session (the default broker launcher requires one).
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
            fields.append(obj.GetText(0, -1, dbus_interface=TEXT))
        for value in fields:
            if any(secret in value for secret in ("demo-only-not-a-real-password",
                                                   "alex@example.test", "A fictional entry",
                                                   "private-draft", "private-preview")):
                raise AssertionError("Entry contents exposed through AT-SPI")
        nodes[role, name] = (obj, description)
        pending.extend(obj.GetChildren(dbus_interface=ACCESSIBLE))
    return nodes


def exercise(bus, app, scenario):
    def wait_for(role, name, description=None, *, absent=None, actionable=False, focused=False):
        deadline = time.monotonic() + 6
        nodes = {}
        while time.monotonic() < deadline:
            if app.poll() is not None:
                raise AssertionError(f"Desktop exited with status {app.returncode}")
            try:
                nodes = snapshot(bus)
                match = nodes.get((role, name))
                if match and actionable and ACTION not in match[0].GetInterfaces(dbus_interface=ACCESSIBLE):
                    match = None
                if match and focused:
                    states = match[0].GetState(dbus_interface=ACCESSIBLE)
                    if not states[0] & (1 << StateType.FOCUSED):
                        match = None
            except dbus.DBusException as error:
                # A redraw can retire an object between GetChildren and GetAll.
                if error.get_dbus_name() not in ("org.freedesktop.DBus.Error.UnknownObject",
                                                 "org.freedesktop.DBus.Error.UnknownInterface"):
                    raise
            else:
                if match and absent not in nodes and (description is None or match[1] == description):
                    return nodes
            time.sleep(0.05)
        raise AssertionError(f"Timed out waiting for {role.value_nick}: {name} {description or ''}; "
                             f"observed {len(nodes)} nodes")

    def click(name, role=Role.PUSH_BUTTON):
        obj, _ = wait_for(role, name, actionable=True)[role, name]
        if not obj.DoAction(dbus.Int32(0), dbus_interface=ACTION):
            raise AssertionError(f"AT-SPI rejected click on {name}")

    if scenario == "onboarding":
        click("Initialize store")
        wait_for(Role.NOTIFICATION, "Enter at least one GPG recipient.")
        picker = "Choose from \u206810\u2069 GPG keys"
        click(picker)
        choice = "Demo key \u20682\u2069 <\u2068key2@example.invalid\u2069>"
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
        wait_for(Role.NOTIFICATION, "GnuPG could not decrypt this entry. Check your private key, smartcard, and system PIN prompt.")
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
        # Wait for each focus transition before sending the next key.
        for key, role, name in [
            ("ctrl+f", Role.ENTRY, "Search names and paths"),
            ("Tab", Role.TREE_ITEM, "login"),
            ("Tab", Role.PUSH_BUTTON, "Open another store"),
            ("Tab", Role.PASSWORD_TEXT, "ENTRY CONTENTS"),
        ]:
            subprocess.run(["xdotool", "key", key], check=True)
            wait_for(role, name, focused=True)
        subprocess.run(["xdotool", "key", "ctrl+a", "type", "private-draft"], check=True)
        wait_for(Role.STATUS_BAR, "Unsaved changes will be discarded when the timer expires or you switch windows.")
        click("Save")
        wait_for(Role.STATUS_BAR, "Entry updated.", absent=(Role.PUSH_BUTTON, "Save"))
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
    dialog = wait_for(Role.PUSH_BUTTON, "Cancel")
    if (Role.PUSH_BUTTON, "Delete") not in dialog:
        raise AssertionError("Delete confirmation did not offer Delete")
    if not any(role == Role.ALERT and f"\u2068{entry}\u2069" in name for role, name in dialog):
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
    for name, size in [("login", 0), ("work/oversized", 17000)]:
        subprocess.run(["gpg", "--batch", "--recipient", email, "--output", store / f"{name}.gpg",
                        "--encrypt"], input=b"private-preview\n" + b"x" * size, check=True)
    return store


def check_frame(window_id):
    # Xvfb has no window manager. Send the same EWMH state changes as a WM.
    with closing(display.Display()) as connection:
        window = connection.create_resource_object("window", window_id)
        state = connection.intern_atom("_NET_WM_STATE")
        maximized = [connection.intern_atom("_NET_WM_STATE_MAXIMIZED_" + axis)
                     for axis in ("HORZ", "VERT")]
        fullscreen = connection.intern_atom("_NET_WM_STATE_FULLSCREEN")
        for flags in ([], maximized, [], [fullscreen], []):
            window.change_property(state, Xatom.ATOM, 32, flags)
            connection.sync()
            deadline = time.monotonic() + 3
            while time.monotonic() < deadline:
                pixels = window.get_image(0, 16, 3, 1, X.ZPixmap, 0xffffffff).data
                # The first pixel alone should differ from the titlebar interior.
                if pixels[4:8] == pixels[8:12] and (pixels[:4] != pixels[4:8]) == (not flags):
                    break
                time.sleep(0.05)
            else:
                raise AssertionError(f"Incorrect window border for state {flags}")


if __name__ == "__main__":
    for scenario in ("demo", "onboarding", "store"):
        with ExitStack() as stack:
            bus = start_accessibility(stack)
            if scenario == "store":
                args = ["--store", make_store(stack)]
            else:
                args = ["--demo" if scenario == "demo" else "--onboarding-demo"]
            app = launch(stack, sys.argv[1], *args)
            window_id = subprocess.check_output(["xdotool", "search", "--sync", "--onlyvisible",
                                                 "--pid", str(app.pid)], timeout=12).splitlines()[0]
            subprocess.run(["xdotool", "windowfocus", window_id], check=True)
            if scenario == "demo":
                check_frame(int(window_id))
            exercise(bus, app, scenario)
            if app.wait(timeout=5) != 0:
                raise AssertionError("Desktop did not exit cleanly")
            print(f"AT-SPI {scenario} integration passed")
