# Foldown v1.4.1

A patch release that fixes Foldown opening off-screen.

## Fixes

- **Window never appeared after launch.** If Foldown was closed while minimized (for example with right-click → Close window on the taskbar), it saved Windows' off-screen placeholder position. Every later launch then opened the window off-screen, leaving only a taskbar entry that did nothing when clicked. Foldown no longer saves window state while minimized, and on startup it ignores any saved position that is not on a connected monitor, so existing installs recover automatically. This also covers windows last used on a monitor that has since been unplugged.
- Launching Foldown while it is already running now restores and shows the existing window if it is minimized, instead of only focusing it.

## Downloads

Download the Windows installer (`Foldown_1.4.1_x64-setup.exe`) or the standalone executable (`Foldown_1.4.1_x64.exe`) from this release.
