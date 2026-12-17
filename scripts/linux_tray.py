"""Optional StatusNotifier tray, attached only while a desktop watcher is present."""
import os,sys
import gi
gi.require_version("Gtk","3.0")
gi.require_version("AyatanaAppIndicator3","0.1")
from gi.repository import Gtk,GLib,Gio,AyatanaAppIndicator3 as App
bus=Gio.bus_get_sync(Gio.BusType.SESSION,None)
owner=os.getppid()
def available():
    return os.getppid()==owner and bus.call_sync("org.freedesktop.DBus","/org/freedesktop/DBus","org.freedesktop.DBus","NameHasOwner",GLib.Variant("(s)",("org.kde.StatusNotifierWatcher",)),None,0,1000,None).unpack()[0]
if not available():sys.exit(0)
tray=App.Indicator.new('vrc-shelf','vrc-shelf',App.IndicatorCategory.APPLICATION_STATUS)
menu=Gtk.Menu()
for label,action in (("Открыть VRC Shelf","show"),("Выйти","exit")):
    item=Gtk.MenuItem(label=label)
    item.connect("activate",lambda _,op=action:print(op,flush=True))
    menu.append(item)
menu.show_all()
tray.set_menu(menu)
tray.set_status(App.IndicatorStatus.ACTIVE)
print("ready",flush=True)
def tick():
    try:
        if available():return True
    except Exception:pass
    Gtk.main_quit()
    return False
GLib.timeout_add_seconds(2,tick)
Gtk.main()
