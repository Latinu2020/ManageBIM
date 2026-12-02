# ManageBIM roadmap

What is planned next. What is already done is in the [changelog](CHANGELOG.md); the features are described in the [README](README.md).
Priorities change with user feedback: bug reports and requests are welcome in [GitHub Issues](https://github.com/Latinu2020/ManageBIM/issues).

## Current release - 0.30.22

Workflows (a node editor with lists from the model and a Selection node) and a path trace Cancel that stops at once. Before it: assistant-guided review (with an AI assistant, or offline with the rules of the application), model health, the issue round trip with Revit
and Navisworks, a dynamic Dashboard, Revit Levels and Walk path, point clouds as a contour in the 2D section, a web viewer with the issues and
viewpoints for the site, and models far from the origin. Before it: very large models, Navisworks Send selection, streamed point clouds.

## Next

In this order (decided with the users, 2026-12-02):

1. **Coordinates far from the origin** - models placed millions of metres from 0,0,0 (georeferenced models, scans in national grids). Done: a model in another coordinate system is placed at the project origin (precision kept to 0.1 mm) and tests at 1e6 m (loading, clash points). Still to do: a "stray elements" warning for models with a few elements far from the building (BCP-FM: a 2 km box because of 31 stray elements), a command to place a model back at its file coordinates, and a check of every reader that writes 32-bit values (glTF, FBX).
2. **Issue round trip with Revit and Navisworks** - done in the next release: an issue is resolved in ManageBIM when its elements change between two versions of the model, and the status and the comments set in Navisworks (Return issues) or Revit (Issues) come back. Still to do: comments typed in Revit, the status of every issue at once from Revit, and a list of the issues that changed in the last update. Cloud services (ACC and others) are not part of this step.
3. **Model health as a product** - done in the next release: a score 0-100 and a grade per discipline (missing name, level, classification, material or geometry, duplicates, duplicate GUIDs), the trend between versions kept in the project, an Excel report and the Dashboard / PDF / Word. Still to do: a rule-based part (the project's own required properties), a health history chart, and a comparison between two projects.
4. **Assistant-guided review** - done in the next release: ready-made flows on top of the AI connection (review a level, fix the critical clashes, improve the model health) where the assistant proposes and you approve every step, and the same window offline with the rules of the application. Still to do: more flows (coordination meeting minutes, handover check), proposals that group similar clashes, and a log of the approved steps kept in the project.
5. **Web viewer for the site** - done in the next release: the single-file viewer carries the issues and viewpoints, works on a phone, and the notes and statuses written on site come back into ManageBIM. Still to do: photos on the notes, sending the notes without a file (a shared folder), and a lighter model for slow phones.
6. **Reference models for every release** - three to five real models (small, medium, very large) measured automatically at every release: loading time, peak memory and frame rate, so a slowdown or a memory growth is caught before it ships.

Also planned, smaller:
- **Very large models** - properties kept on disk and loaded on demand (most of the memory of a huge model), progressive loading, level of detail by zone, a better simplification of the biggest elements and a limit setting.
- **Point clouds** - streaming decimation for scans of 100 million points and more; the thickness of the 2D slab as a setting.
- **Releases** - code signing of the installer (needs a certificate) and a faster release pipeline.
- **OpenCascade everywhere** - the official installer carries the OpenCascade runtime (STEP, IGES, BREP, FCStd and the 3D solids of DWG files, such as those from Civil 3D or Plant 3D); local test builds do not yet. To do: build OpenCascade once on the development PC (`toolsuild-occt.ps1`) so every test installer is complete, check that a DWG with 3D solids opens on a computer without Autodesk products, and run the OpenCascade reader in a separate process so a damaged STEP or DWG solid cannot close the application.

## Not planned

Features that need a service to run (cloud accounts, subscriptions) and anything that would send model data away from the computer without an explicit action.
