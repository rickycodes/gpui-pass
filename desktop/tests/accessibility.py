"""Black-box Linux integration test. Run with bash scripts/test-accessibility.sh."""

import os
import subprocess
import sys
import time
from contextlib import ExitStack

import dbus
import gi

gi.require_version("Atspi", "2.0")
from gi.repository.Atspi import Role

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
                                                   "alex@example.test", "A fictional entry")):
                raise AssertionError("Demo entry contents exposed through AT-SPI")
        nodes[role, name] = (obj, description)
        pending.extend(obj.GetChildren(dbus_interface=ACCESSIBLE))
    return nodes


def exercise(bus, app):
    def wait_for(role, name, description=None):
        deadline = time.monotonic() + 6
        while time.monotonic() < deadline:
            if app.poll() is not None:
                raise AssertionError(f"Desktop exited with status {app.returncode}")
            try:
                nodes = snapshot(bus)
            except dbus.DBusException as error:
                # A redraw can retire an object between GetChildren and GetAll.
                if error.get_dbus_name() not in ("org.freedesktop.DBus.Error.UnknownObject",
                                                 "org.freedesktop.DBus.Error.UnknownInterface"):
                    raise
            else:
                match = nodes.get((role, name))
                if match and (description is None or match[1] == description):
                    return nodes
            time.sleep(0.05)
        raise AssertionError(f"Timed out waiting for {role.value_nick}: {name} {description or ''}")

    def click(name, role=Role.PUSH_BUTTON):
        obj, _ = wait_for(role, name)[role, name]
        if not obj.DoAction(dbus.Int32(0), dbus_interface=ACTION):
            raise AssertionError(f"AT-SPI rejected click on {name}")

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
    if app.wait(timeout=5) != 0:
        raise AssertionError("Desktop did not exit cleanly")


if __name__ == "__main__":
    with ExitStack() as stack:
        bus = start_accessibility(stack)
        app = launch(stack, sys.argv[1], "--demo")
        subprocess.run(["xdotool", "search", "--sync", "--onlyvisible", "--name",
                        "Password store", "windowfocus"], check=True, timeout=12)
        exercise(bus, app)
    print("AT-SPI demo integration passed")
