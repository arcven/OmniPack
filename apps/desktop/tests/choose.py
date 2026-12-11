"""Fill a standard file dialog belonging only to the smoke test's process."""
import ctypes
from ctypes import wintypes
from pathlib import Path
import sys
import time

user32 = ctypes.WinDLL("user32", use_last_error=True)
callback = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
user32.EnumWindows.argtypes = [callback, wintypes.LPARAM]
user32.EnumChildWindows.argtypes = [wintypes.HWND, callback, wintypes.LPARAM]
user32.GetClassNameW.argtypes = [wintypes.HWND, wintypes.LPWSTR, ctypes.c_int]
user32.SetWindowTextW.argtypes = [wintypes.HWND, wintypes.LPCWSTR]
user32.GetDlgItem.argtypes = [wintypes.HWND, ctypes.c_int]
user32.GetDlgItem.restype = wintypes.HWND
user32.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
user32.SendMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
user32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
user32.IsWindowVisible.argtypes = [wintypes.HWND]
user32.GetParent.argtypes = [wintypes.HWND]
user32.GetParent.restype = wintypes.HWND
user32.GetDlgCtrlID.argtypes = [wintypes.HWND]
pid, target = int(sys.argv[1]), str(Path(sys.argv[2]).absolute())


def typename(hwnd):
    name = ctypes.create_unicode_buffer(256)
    user32.GetClassNameW(hwnd, name, 256)
    return name.value


def dialogs():
    matches = []
    @callback
    def check(hwnd, _):
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and typename(hwnd) == "#32770" and user32.IsWindowVisible(hwnd):
            matches.append(hwnd)
        return True
    user32.EnumWindows(check, 0)
    return matches


seen_controls=set()
for _ in range(200):
    for hwnd in dialogs():
        edits = []
        @callback
        def collect(child, _):
            if typename(child) == "Edit" and user32.IsWindowVisible(child):
                edits.append(child)
            return True
        user32.EnumChildWindows(hwnd, collect, 0)
        ok = user32.GetDlgItem(hwnd, 1)
        for edit in edits:
            parent = user32.GetParent(edit)
            seen_controls.add((user32.GetDlgCtrlID(edit),typename(parent),user32.GetDlgCtrlID(parent)))
            filename_combo = (user32.GetDlgCtrlID(edit) == 1001 and
                              typename(parent) == "ComboBox" and user32.GetDlgCtrlID(parent) == 0)
            if user32.GetDlgCtrlID(edit) in (1148,1152) or user32.GetDlgCtrlID(parent) == 1148 or filename_combo:
                if ok:
                    user32.SendMessageW(hwnd, 0x0028, edit, 1)  # WM_NEXTDLGCTL
                    user32.SendMessageW(edit, 0x00B1, 0, -1)    # EM_SETSEL
                    for char in target:
                        user32.SendMessageW(edit, 0x0102, ord(char), 1)  # WM_CHAR
                    time.sleep(.25)
                    entered = ctypes.create_unicode_buffer(len(target) + 2)
                    user32.SendMessageW(edit, 0x000D, len(entered), ctypes.addressof(entered))
                    if entered.value != target:
                        sys.exit("Test picker did not contain the exact fixture path")
                    user32.PostMessageW(edit, 0x0100, 13, 1)
                    user32.PostMessageW(edit, 0x0101, 13, 1)
                    time.sleep(.65)
                    if hwnd in dialogs():
                        user32.PostMessageW(ok, 0x00F5, 0, 0)  # BM_CLICK after navigation
                    sys.exit(0)
    time.sleep(.15)
raise SystemExit("No supported file-name field in the test picker. Control identifiers: "+str(sorted(seen_controls)))
