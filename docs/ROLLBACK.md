# Going back to 0.30.26

If 0.31.0 does not work for you, go back to the last 0.30 release. Nothing you made is lost.

## Get the old version

Every installer is kept on the [Releases page](https://github.com/Latinu2020/ManageBIM/releases):

| Version | Installer | Also there |
|---|---|---|
| 0.30.26 (last stable 0.30) | `ManageBIM-Setup-0.30.26.exe` | portable zip, Linux AppImage, FreeBSD package |
| 0.31.0 release candidates | `ManageBIM-Setup-0.31.0-rcN.exe` and its `.sha256` | portable zip |

## How

1. Close ManageBIM. Uninstall 0.31.0 in Windows *Settings > Apps* (your settings and projects stay).
2. Run `ManageBIM-Setup-0.30.26.exe`. Installing over 0.31.0 also works: the setup removes the old application files first.
3. The Revit, Navisworks and AutoCAD add-ins are replaced with the 0.30.26 ones when you tick them in the setup.

## What you keep

- **Projects (`.bimd`, `.bimr`)**: the file format did not change between 0.30.26 and 0.31.0, so files saved by 0.31.0 open in 0.30.26.
- **Cache (`.bimc`)**: the cache format is the same (version 3). A cache written for another reader version is treated as outdated and rebuilt from the source model the next time it is opened, so the first open of a big model is slower.
- **Settings**: `settings.json` is read by 0.30.26 as it is; settings that only 0.31.0 knows (density, accessibility, report templates, user tabs) are ignored.
- **Backups**: copies of the `.bimd` made before a save are in `%LOCALAPPDATA%\ManageBIM\Backups` and are removed after 30 days.

## What you lose

The features added in 0.31.0 are not there in 0.30.26: the new ribbon and view cube, the Dashboard rules and history, the 2D contour from a point cloud, the web viewer, and the fixes for large IFC files. Data created with them stays in the file and shows again when you return to 0.31.0.
