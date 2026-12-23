# Going back to 0.33.3

If 0.35.0 does not work for you, go back to the last stable release, 0.33.3. Your projects, caches and settings stay.

## Get the old version

Every installer is kept on the [Releases page](https://github.com/Latinu2020/ManageBIM/releases):

| Version | Installer | Also there |
|---|---|---|
| 0.33.3 (last stable) | `ManageBIM-Setup-0.33.3.exe` and its `.sha256` | portable zip, Linux AppImage, FreeBSD package |
| 0.35.0 release candidates | `ManageBIM-Setup-0.35.0-rcN.exe` and its `.sha256` | portable zip, Linux AppImage, FreeBSD package |

## How

1. Close ManageBIM. Uninstall 0.35.0 in Windows *Settings > Apps* (your settings and projects stay).
2. Run `ManageBIM-Setup-0.33.3.exe`. Installing over 0.35.0 also works: the setup removes the old application files first.
3. The Revit, Navisworks and AutoCAD add-ins did not change between 0.33.3 and 0.35.0, except that the setup of 0.33.3 has no add-in for AutoCAD / Plant 3D 2025 and later. Tick them in the setup to install them again.

## What you keep

- **Projects (`.bimd`, `.bimr`)**: files saved by 0.35.0 open in 0.33.3. See below for the site notes.
- **Cache (`.bimc`)**: the format (version 3) is the same. The caches of IFC and Revit files have a newer reader version in 0.35.0, so they are written again once in each direction; the others open as they are. 0.35.0 also writes a cache for a model it had to simplify; 0.33.3 opens it as it is, with the "Simplified" warning, without checking that it fits the memory of the computer. If you copied such a cache to a computer with less memory, delete it: the model is read from the source again.
- **Settings**: `settings.json` has the same fields in both versions.
- **Backups**: copies of the `.bimd` made before a save are in `%LOCALAPPDATA%\ManageBIM\Backups` and are removed after 30 days.

## What you lose

The changes of 0.35.0 are not there in 0.33.3 (see the [changelog](../CHANGELOG.md)). 0.33.3 ignores the ids of the notes from site and of the review comments, and which photo belongs to which note: **a project saved again by 0.33.3 loses them**, so a note edited or deleted on site afterwards is no longer matched with the one already in the project. Keep a copy of the project before you save it with 0.33.3.
