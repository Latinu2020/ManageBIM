# Point cloud reconstruction - design (stage 1 in detail)

Status: for approval. Nothing is built.

## Why

The user aligns drawings (DWG overlays) with a point cloud. A plan extracted from the cloud that is closer to reality than today's slab of points would help that alignment. The extraction should come from a reconstruction the user can see and judge first, so a wrong reconstruction is noticed before a wrong plan is made. The density of the cloud matters for the result.

## Goals

- A **Reconstruction mode** in the main 3D view: only the point cloud is shown, with the existing section box to cut it.
- Later stages (separate designs): the reconstruction itself, the 2D extraction from a cut (with export to PDF and DWG), the alignment of drawings.

## Non-goals and anti-goals

- No change to the 2D drawings of today (the section views, the Multi-view, `cloud_contour`): they stay as they are.
- Nothing is written beside the user's files, and nothing new goes into the project in stage 1.
- Anti-goal: a reconstruction that invents what the scanner did not see.
- Not in stage 1: planes, meshes, 2D extraction, alignment.

## Constraints

- One camera and one section box exist in the application (`App.cam`, `App.section`); stage 1 reuses them.
- The point cloud is the one already loaded (`Model.cloud`), at the density set in View › Point Cloud. A separate change raises the load limit to 100 million points and the default density to 100 %.
- Rule from the user: a `.bimc` holds every entity, and the application leaves no files beside the user's own.

- **Separate module (user's request):** the reconstruction logic lives in its own folder module `src/recon/`, independent of the UI and `App`, so stages 2-4 (planes, 2D extraction, alignment) stay testable on their own. A second crate or a separate program was considered and not chosen: more build and release work, and it would duplicate the cloud loading and the PDF/DWG exporters.

## Approaches considered (stage 1)

1. A separate window with its own 3D view: needs a second camera and section box drawn into an image; the most work. Not chosen.
2. **A mode in the main 3D view (chosen by the user):** the model is hidden, the cloud and the existing section box stay, the controls sit in a side panel. Smallest, reuses the section box with its handles.
3. Only a top-down slice like the 2D window: no 3D preview. Not chosen.

## The design (stage 1)

- A button **Reconstruction** in the ribbon, in the *Scene* group next to *Point Cloud*, enabled when a cloud is loaded.
- While the mode is on: the meshes and drawings of the models are not drawn, the point clouds are, the section box is shown fitted to the cloud (my call: it starts around the whole cloud, the user then stretches it).
- A side panel: section box on / off, *Fit to cloud*, point size and the density of the cloud (the existing settings, not new ones).
- Turning the mode off restores the view as it was (my call: the camera and the section box state are remembered).
- State lives in the application only; the project file does not change.

## Stages after this one (each gets its own design)

2. Reconstruction in the same preview: planes (walls, floors) found on a thinned cloud and drawn over the points; what the scan did not see is marked, not filled.
3. 2D extraction: the section plane cuts the reconstruction; the result is a separate drawing, not the existing 2D views. It exports to **PDF and DWG** with the exporters the 2D view already has (model space or a sheet at a standard scale, title block), so the drawing can be aligned in AutoCAD or printed. Requested by the user.
4. Alignment of drawings with the cloud (the hard part; how the user aligns today decides the design: picked point pairs or by eye).

## Test of stage 1

- With the mode on and off, the 2D output of the same cut (`cloud_contour`) is identical.
- Turning the mode on and off leaves `project_file()` unchanged.
- The cloud draw list in the mode contains the cloud and no mesh.

## Left to the builder

Where the mode flag lives in `App`, how the draw lists skip the meshes, the layout of the side panel, the button icon.
