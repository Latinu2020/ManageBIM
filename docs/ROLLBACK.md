# Going back to 0.35.0

If 0.36.0 does not work for you, go back to the stable release before it, 0.35.0. Your projects, caches and settings stay.

## Get the old version

The installer is on the [Releases page](https://github.com/Latinu2020/ManageBIM/releases):

| Version | Installer | Also there |
|---|---|---|
| 0.35.0 | `ManageBIM-Setup-0.35.0.exe` and its `.sha256` | portable zip, Linux AppImage, FreeBSD package |

## How

1. Close ManageBIM. Uninstall 0.36.0 in Windows *Settings > Apps* (your settings and projects stay).
2. Run `ManageBIM-Setup-0.35.0.exe`. Installing over 0.36.0 also works: the setup removes the old application files first.
3. The Revit, Navisworks and AutoCAD add-ins did not change between 0.35.0 and 0.36.0. Tick them in the setup to install them again.

## What you keep

- **Projects (`.bimd`, `.bimr`)**: the format is the same in both versions.
- **Cache (`.bimc`)**: the format and the reader versions are the same, so nothing is written again.
- **Settings**: `settings.json` has the same fields in both versions.
- **Pages for site**: the notes of a page made with 0.36.0 are read by 0.35.0, and the other way round.
- **Backups**: copies of the `.bimd` made before a save are in `%LOCALAPPDATA%\ManageBIM\Backups` and are removed after 30 days.

## What you lose

The changes of 0.36.0 are not there in 0.35.0 (see the [changelog](../CHANGELOG.md)): the new look, the state of the project in *Properties*, the start of the *Dashboard* and the web viewer for phones.
