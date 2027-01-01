# ManageBIM - changelog

The version is shown in **View › Help › About** and in the properties of `ManageBIM-Setup-<version>.exe`.
For every release: bump the version in `Cargo.toml` (and `installers\setup\Cargo.toml`) and add a section here.

## Unreleased

Repairs from an audit of the code. The first four concern work that could be lost without a message.

- **Shared issues are no longer deleted by a new project**: it removed the team's issues in the previous project's shared folder. What you change or delete while the folder is not reachable is now kept after you save and reopen the project.
- **Clash approvals stay on the right clash** when several elements have the same name and no GUID; the comment and the assignee stay with them.
- **A `.bimd` is not saved without the lines of a drawing**: when its DWG / DXF is no longer on the disk, the save stops with an error.
- **Answers from the Revit / Navisworks add-ins are kept until you save**: if you close the project without saving, you get them again the next time you open it.
- **5D cost checks the units**: a price per m² is no longer multiplied by a volume. The group is marked and left out of the totals, with its budget. "1.250 lei" is read as 1250 when the other prices in the file have decimal commas; if that is unclear, you get a warning.
- **Issues are resolved automatically only when their elements are moved, reshaped or removed.** When only properties change, the issue gets a comment and stays open.
- **No `.bak` or `.mbplane` file beside your files**: the copy of the previous `.bimr` is in the application's folder, like the one of the `.bimd`, and *Cut to DWG* no longer writes a `.mbplane`. Old ones are still read.
- **AI connection**: with *Allow changes* off, it can no longer hide, show or isolate elements, or change the render settings.
- **Scripts** read one copy of the model's elements; before, each run made nine.
- **Cache files** are written safely when two windows, or two colleagues on a shared folder, open the same model at the same time.

## 0.36.0 - 2026-12-29

Stable release: the new look, easier to read, with the structure you know - the ribbon, the horizontal toolbar, the *Tree* and *Properties* palettes. The main changes since 0.35.0:

- **A cleaner look**: the ribbon, the panels and the 3D view are rounded cards with space between them, on all six themes; larger text and better contrast.
- **The ribbon keeps its labels** when a tab does not fit, in a small window or at 125 % and 150 % display scale: the groups without room fold into one button that opens them. Before, the whole tab became icons without text. (New after rc2.)
- **Icons for every button**: *Line*, *Rectangle*, *Angle*, *Annotate*, *Move*, *Align* and the *High Contrast* theme had none on a computer without a font that holds their symbol. (New after rc2.)
- **Properties without a selection** shows the state of the project - open clashes, open issues, model health, model checks; each line opens its panel.
- **Dashboard**: starts with the critical clashes to solve first, with the recommendation and a button to the first one.
- **Web viewer** usable on a phone, in a small window and with the keyboard; the model stays in view while a note or a photo is added.
- **File dialogs on Linux and FreeBSD** no longer use the zbus library (RUSTSEC-2026-0724).
- **Romanian**: one word for clashes, *coliziuni*, in the whole interface.
- **Open, Append and Save windows stay in front**: they belong to the main window now. Before, Windows could leave them behind the other windows.
- **DWG / DXF: the arcs of polylines** were drawn as the rest of their circle - small arcs became huge circles around the drawing. The curved edges of hatches are arcs too, not straight lines. The caches of drawings are made again once.
- **Error messages** stay 12 seconds instead of 6, and a STEP, IGES, BREP or FreeCAD file opened on Linux or FreeBSD says clearly that it needs Windows.
- **Script Library**: the *Parameters* of each script open on their own.
- **Licence**: still MIT; the name of the author is in `LICENSE`.

The work modes of 0.36.0-rc1 are not part of it. Projects and settings are the ones of 0.35.0, and so are the caches, except those of DWG / DXF drawings.

## 0.36.0-rc2 - 2026-12-27

Second release candidate of 0.36.0: the familiar structure of the window, with the cleaner look.

- **Work modes removed**: the rail on the left of 0.36.0-rc1 repeated the ribbon tabs and made the window harder to follow. The ribbon with all its tabs is the only menu again, as in 0.35.0, and the 3D view gets the space back; the panels stay as they are now.
- **Tree palette**: its tabs, the pin and the menu sit on one row, level with the title of Properties, instead of breaking on two. The strips of the auto-hidden panels no longer cut their icons.
- **Properties without a selection** no longer repeats the number of models and elements of the status bar.
- **File dialogs on Linux and FreeBSD** no longer use the zbus library (RUSTSEC-2026-0724: another program could stop them from answering). Nothing changes on Windows.

## 0.36.0-rc1 - 2026-12-27

First release candidate of 0.36.0: a new look with work modes, and a web viewer that works on a phone.

- **Work modes**: a rail on the left - Explore, Coordination, Drawings, Review, All. A mode shows the four ribbon tabs of its task instead of fourteen, opens its panels and remembers how you arranged them. *All* is the full interface and stays the default.
- **A new look**: the ribbon, the panels and the 3D view are rounded cards with space between them, on every theme; the text is 14 px unless you chose another height. The navigation bar fits in a narrow 3D view.
- **Properties without a selection**: the state of the project - open clashes, open issues, model health, model checks; each line opens its panel.
- **Dashboard**: the critical clashes to solve first, with the recommendation and a button to the first one, above the indicators.
- **Easier to read on every theme**: the text on the accent buttons and the status colours (good, watch, act) keep a contrast of at least 4.5:1 on all six themes; the colours come from the theme instead of being fixed in each window.
- **Web viewer on a phone**: the model stays on top with the list under it, so a note or a photo is added while the issue or the clash is seen. Before, the list closed when an item was chosen, and on a page with issues the chosen clash was lost when the list came back. Larger buttons, with their names; the *List* button changes between the list and the properties.
- **Web viewer in a small window**: the buttons at the top no longer wrap and get cut; they become icons with a tooltip.
- **Web viewer with the keyboard**: issues, clashes and the model tree open without a mouse (arrows, *Enter*, *V* to show or hide), with a visible focus.
- **Web viewer**: a button that is on is told apart from one the mouse is over; a clash shows the two elements first and its number under them; better contrast.

## 0.35.0 - 2026-12-26

Stable release: everything from the eleven release candidates below, the same application as 0.35.0-rc11. The main changes since 0.33.3:

- **Revit files (.rvt) open with their real geometry**, without Revit, Navisworks or a conversion. When the built-in reader cannot open a file, the reason is shown and Navisworks converts it only if you ask.
- **Many files at once** wait in a queue and no longer fill the memory; a very large model opens from its cache (BCP-FM, 34 million triangles: about 25 s instead of 163 s) and moves smoothly in 3D.
- **DWG / DXF** open from the start page, only the ticked layers are imported, and the Draft preview keeps its size.
- **2D drawings**: large Revit projects keep their scale without freezing, element labels stand outside the elements, no false lines across walls.
- **Site**: one .html file with the model, issues, clashes, notes and photos; *Site updates* previews a file before importing it; notes and photos can be edited and deleted.
- **Coordination**: a compact Clash Detective, see-through coordination objects, report sections with their own limits.
- **BCF 2.1 / 3.0 and IDS** follow the buildingSMART schemas: section planes, colours, several views per issue, `partOf` with every relation.
- **Interface**: new interface library (egui 0.38.1), a friendlier start page, the interface and the manual in English and Romanian.
- **Add-ins**: the setup carries the add-in for AutoCAD / Plant 3D 2025 and later; *Help › Add-ins* installs a missing one.
- **Damaged LAZ files** are reported as an error instead of closing the application.

The caches of IFC and Revit files are written again once, on the first open.

## 0.35.0-rc11 - 2026-12-24

Eleventh release candidate: many files at once, the Draft preview window and Revit files the built-in reader cannot open.

- **Many files appended at once**: one per processor core (8 at most) is read at the same time, and fewer when memory is short; the others wait in a queue (one line in the view, with *Cancel*). Before, all of them started together. The search lists are built once, after the last file, and *Open* stops the files still being read.
- **Draft preview (DWG / DXF)**: the window keeps its size; it shrank to the height of a short layer list, with the drawing hanging out of it. Long layer names are cut to their column.
- **Revit files the built-in reader cannot open** are no longer sent to Navisworks without asking: the reason is shown, with the choice to convert. A file whose elements have no shape says which elements it holds.
- **The loading bar** keeps a long message inside it.

## 0.35.0-rc10 - 2026-12-24

Tenth and last release candidate: fixes in the 2D drawings of large Revit projects and in the page for site.

- **Web viewer**: typing a note no longer presses the keyboard shortcuts of the page (the letter *a* closed the clash and the text was lost), and the text not added yet stays when a status or a photo is set.
- **Web viewer on a phone**: two fingers zoom and move the model; before, it could only be turned.
- **Statuses from site**: a status set back to the one of the page is sent too, and a status already imported no longer comes over a newer one set in ManageBIM when the page is saved again.
- **2D Drawing Preview on large Revit projects**: the drawing could shrink until the building was a dot on a sheet of tens of kilometres, and the window froze. Close grids with long names and hundreds of wall labels asked for a smaller scale, grew with it and asked again. The building now keeps its place on the sheet: at most four rows of grid bubbles, labels that go around them, and on a crowded sheet only the labels with free paper next to their element.
- **The 2D window no longer computes the drawing on every frame**, only when something in it changes; the labels are placed several times faster.
- **No false lines across walls** in the 2D drawings: a wall cut for a door or a window had a line at the head of the opening over its whole length (Revit, IFC).
- **Wall labels** show the type without the Revit family: *Interior - 5" Partition* instead of *Basic Wall:Interior - 5" Partition*.

## 0.35.0-rc9 - 2026-12-23

Ninth release candidate: Revit files with their real geometry, the DWG / DXF layer window, a cleaner Clash Detective and Dashboard, more of BCF and IDS.

- **Clash Detective** is compact on a wide panel: the tests in a list on the left, the rare commands in the "..." menu. The note of a clash stays inside the 3D view.
- **Dashboard and themes**: even cards; texts have a better contrast on every theme.
- **Help › Add-ins** shows the Autodesk programs found and installs a missing add-in, also for a program installed after ManageBIM.
- **Add-in installers**: `--list` only shows the programs found and whether the add-in is installed (it used to install it), and an unknown argument changes nothing.
- **Uninstall** also removes the `.bimd` file type from the registry.
- **Messages in Romanian**: the messages in the corner and in the notification list are translated; the log stays in English.
- **Ten minutes with the demo**: a short first project on the first page of the manual.
- **The manual and the clash advice in Romanian**: both follow the language of the interface; the reports keep the advice in English.
- **IDS**: `partOf` works with every relation (assembly, group / system, nested, filled opening, spatial container), `totalDigits` / `fractionDigits` and several patterns are checked, and a specification for another IFC version is marked. The IFC caches are rebuilt once, on the first open.
- **BCF**: section planes, colours, hidden / isolated elements and several views per issue are written and read; an issue has a row of views in the Viewpoints panel.
- **Report templates**: each section has its own limit of rows and, for the clash sections, *open only*.
- **Revit files (.rvt) with their real geometry, no conversion.** Doors, windows, furniture, railings and equipment were shown as boxes: the application did not ask the built-in reader (rvt-rs, now 0.30) for the geometry Revit saves in the file. Revit 2015 - 2027; the older caches are read again once. No Revit, Navisworks or intermediate file is needed.
- **Large Revit projects**: a part of the file over 256 MB was left out without a message; it is read now, and anything the reader leaves out or simplifies is listed in the warnings of the model. A file without elements says so instead of a message about glTF.
- **Openings as deep as their wall** (IFC and Revit) are always cut: when the opening ended exactly in the faces of the wall, the wall could close the window. The IFC caches are read again once.
- **Open with** in Windows Explorer offers ManageBIM for .rvt files too.
- **DWG / DXF opened from the start page**: nothing happened, because the window that asks for the layers was not drawn there. It is shown now.
- **The layers of a DWG / DXF**: the list went empty at once and every layer was imported whatever was chosen. All layers are ticked at first and only the ticked ones are imported, solids and blocks included. A partial import is not written to the `.bimc` cache, which always holds the whole drawing. *Open* now replaces the open models, as for the other formats.

## 0.35.0-rc8 - 2026-12-22

Eighth release candidate: one page for the site, see-through coordination objects, the AutoCAD / Plant 3D 2025+ add-in.

- **AutoCAD / Plant 3D 2025+**: the setup from GitHub did not carry the add-in for these versions (only the one for 2021-2024); it is built now.
- **Coordination objects** are see-through boxes in 3D, also behind walls; a button in the bar under the view switches all of them on and off.
- **Site updates**: the files from site are listed with a preview and imported on a click; what you edit or delete stays so. *Update page* writes the page for site again, *Open folder* shows the shared folder.
- **Web viewer**: *Save HTML*, *Send notes* and auto-save write one .html file with the model, issues, clashes, notes and photos (no .json beside it).

## 0.35.0-rc7 - 2026-12-22

Seventh release candidate: site notes, drawing labels and the interface.

- **Site updates**: notes and photos can be added, edited and deleted there.
- **Web viewer › Save HTML**: the page is saved with the notes and photos inside, with the notes file (.json) beside it. Site updates › Import file reads both.
- **2D drawings**: element labels stand outside the elements, on free paper, with a short arrow, in line with their neighbours.
- **Interface**: titles and the active tab use Inter SemiBold; active buttons have filled icons. The bar under the 3D view has a button for the grids.
- **Web viewer**: each clash and issue carries only its last note; the whole history stays in ManageBIM.
- **The bottom panel** (Clash Detective) keeps the height you give it: its title bar and buttons no longer go under the 3D view.
- **Coordination objects** are outlined over the model, so a zone inside closed walls is seen; the eye in the tree hides it.

## 0.35.0-rc6 - 2026-12-22

Sixth release candidate: the BCF export is corrected.

- **BCF 3.0 export** follows the buildingSMART schema: `extensions.xml`, the viewpoints inside the topic and the aspect ratio of the camera were missing. **BCF 2.1 and 3.0**: the elements without an IFC GUID (Revit, Navisworks, DWG) are written the way the schema asks, and are found when a BCF from another program is imported.

## 0.35.0-rc5 - 2026-12-22

Fifth release candidate: a friendlier interface, in English and Romanian.

- **A friendlier start**: a greeting, two large buttons (open a model, try the demo) and the recent files with a picture of the model. The pictures are in the application's own folder (`%LOCALAPPDATA%\ManageBIM\thumbs`), never beside your files; none are taken in private mode and they go away with the Recent list.
- **A shorter welcome**: three steps and the choice of the language, English or Romanian. The start page, the application bar, the whole ribbon (names and tooltips), the 3D navigation bar and the status bar are now in Romanian too.
- **Settings and all the panels in Romanian**: the Settings window, every panel and its tooltips, the dialogs, the command palette (which also finds the Romanian names), the workflow and the script builder follow the language of the application. The property names stay as they are in the model, so Find Items works with them; the messages in the corner and the manual are still in English.
- **Panels fit at the sides**: Sectioning, Coordinates, Render, Project, Animations, Compare and the Model Checker put their columns one under another in a narrow place, instead of drawing them over each other. Find Items, TimeLiner and Clash Detective scroll sideways. In Properties a long name or value is shortened, with the whole text in the tooltip.
- **Search in Settings** finds a word while you type it, in English and in Romanian (with or without diacritics).
- **Icons**: the ones drawn as a broken box (Float, Maximize, Duplicate and others) are now real icons. The last column of the Quantities table is next to the others.
- **A calmer ribbon**: softer outlines, unavailable buttons are no longer outlined, grey texts are easier to read, and the *Loaded* message no longer covers the 3D tool bar.
- **High Contrast**: titles and other strong texts were black on black.

## 0.35.0-rc4 - 2026-12-22

Fourth release candidate: one fix.

- **A damaged LAZ file can no longer close the application**: with a damaged chunk count the decompression library asked for tens of gigabytes of memory, which ends the process (0.35.0-rc3 only handled its panics). The count is checked first.

## 0.35.0-rc3 - 2026-12-22

Third release candidate: one fix.

- **A damaged LAZ file no longer stops the application**: the decompression library could panic on it; it is now reported as an error.

## 0.35.0-rc2 - 2026-12-21

Second release candidate: very large models open and run much faster, and the ribbon and the panels line up.

- **A very large model opens from its cache**: a model cut down to the triangle budget (BCP-FM, 728 601 elements, 34 million triangles) was never written as a `.bimc`, so every open read the whole source again (about 163 s). It is written now (179 MB) and opens in about 25 s. The cache keeps its "Simplified" line; a computer with less memory than the one that wrote it reads the source again and replaces the cache.
- **The NWD read is faster**: one parallel pass over the elements instead of batches in which every core waited for the heaviest element: the read of BCP-FM 142 -> 98 s, the whole load 151 -> 107 s, the same model. Cancel still stops it in under 2 seconds.
- **A smooth 3D view on a very large model**: the frame of BCP-FM from 39 ms to 15 ms (the Selection Tree no longer copies 728 thousand ids every frame, the draw lists are built on all cores).
- **The ribbon lines up**: all the group cards are as tall as the tallest one and end on the same line (the bottom of some was cut off), and the docked panels (Selection Tree, Properties) sit flush under the ribbon and above the status bar, with square corners and no black corners or a black strip at the window edge.
- **The Settings window opens on the start page** (the Settings button and *Open Settings* of the welcome dialog did nothing there).
- A visual test of the interface (nine screens compared with reference pictures) joins the tests.

## 0.35.0-rc1 - 2026-12-21

Release candidate: the interface library moved from egui 0.29 to 0.38.1 (the 3D drawing and the add-ins are untouched). Please look at menus, dialogs and panels and report what looks different.

- **New interface library (egui 0.38.1)**: menus and drop-downs, panels, shadows and rounded corners were rewritten for it; the look is meant to stay the same.
- **Photos on site follow their note**: remove a photo from a note in the web viewer (*Edit › Remove photo*) or delete the note, and the old photo is dropped from the issue or from the clash gallery in ManageBIM when the notes are sent again; before, the old photos stayed in the history.
- **The web viewer notes page looks more professional**: line icons instead of emoji, notes as cards with their state (*Sent* / *Not sent yet*), *Send notes* as the main button.
- The code of the application window is split into smaller files (no change for the user).

## 0.33.3 - 2026-12-18

- **Grids and Levels windows redone**: the tools in one bar at the top, level names shown whole, the labels of close levels in the elevation no longer on top of each other, and a plan preview of the axes with their bubbles.
- The web viewer is tested in a headless browser on every push (open the page, add a note, save it once).

## 0.33.2 - 2026-12-17

- **Coordination meeting minutes** (*Share › Minutes*, also in the Assistant review window): a Word file with where the project stands, the actions by person (open issues and clashes, the most severe first, "not assigned yet" last), what was resolved and decided since the last minutes, the notes and photos from site, and room for who was present and the next meeting. The date is kept with the project, so the next minutes show only what is new.
- **Handover check** (Assistant review): the issues still open, the clash tests with clashes not resolved or approved, the notes from site not read yet and the failing model checks - each one to confirm or to fix; "Ready for handover" when nothing is open. The AI assistant has the same two flows (`meeting_minutes`, `handover_check`).
- **E57 scans use much less memory while they open**: the points are decoded packet by packet instead of keeping the whole scan in memory first - a 62 million point scan peaks at 1.76 GB instead of 3.16 GB, with exactly the same points.
- **Send notes on a PC too**: the web viewer has the *Send notes* button in Chrome / Edge on a PC as well, and it saves the notes and photos straight into the shared folder of the project (chosen once, the browser remembers it), so ManageBIM picks them up by itself; a browser without that (Firefox) saves them in Downloads. Before, the button was only on phones and the notes written on a PC never left the browser.
- A second send in the same minute is no longer lost: the notes file has the second in its name (ManageBIM applies every file name once).
- **The Site updates window, redone**: the shared folder with a status dot (connected / not saved with the project / not set), the notes files in Downloads with *Import new*, All / Clashes / Issues with counts and a search, and for the chosen item its status, the photo large with thumbnails, the notes as cards with who and when, and *Show in 3D*. Translated into Romanian.
- **A new installer look**, like a technical drawing: an isometric structure with services and a clash on the welcome page, capabilities and results as ruled tables, a title block with version and platform, the add-ins with the versions found, the space needed, and the Windows fonts for drawings (Bahnschrift, Consolas). The installation itself is unchanged.
- **Auto-save from the web viewer** (Chrome / Edge on a PC): choose the shared folder once and every note and status is saved there by itself; each note says whether it was sent.
- **Discreet level marks in 3D**: a small name and elevation beside the model, never covering one another; only the sectioned level (or the one you are in) shows its outline. A level or grid line next to the camera no longer costs thousands of dashes.
- **Notes in the web viewer**: your notes can be edited and deleted; a note already sent is marked ✓ and is not sent again (nor an old status, which used to overwrite a newer one set in ManageBIM).
- **The installer keeps your files**: a folder that only holds a `ManageBIM.exe` (the portable version unzipped on the Desktop, say) is no longer emptied; ManageBIM is installed in a `ManageBIM` subfolder there.
- **Safer with files from others**: an archive (.ifczip, .bimd, BCF, 3MF, .xlsx) unpacks to no more than the size it declares, and the web viewer shows only a real photo from the notes.
- The README screenshots and the online page show the current interface; the page has a live demo model (turn it in the browser) and a Romanian version.

## 0.33.1 - 2026-12-17

Site updates in one window, and the shared folder always in sight:

- **Site updates window** (*Share › Site updates*): where the notes come from - the shared folder of the project (*Sync now*, *Change…*) and the notes files in Downloads (*Import*, or *imported* once read) - and, on the tabs *Browser / Clashes / Issues*, every clash and issue that has something from site: its photo large (◀ ▶ when there are more), its status, *Go to* in the 3D view, and its notes.
- **The shared folder shows in the status bar**: *● Shared: <folder>*, green when it can be read, amber when it cannot or when the project is not saved yet (the folder is kept with the project, so an unsaved one is forgotten when ManageBIM closes). A click opens Site updates.
- **Shared Issues moved to the Share tab** (Share…, Site updates, Sync, Stop Sharing); the second *Site updates* button in *Coordination* and the group in *Review* are gone.
- **Web viewer**: *⬇ Download notes (n)* sits at the top, after *Measure*, with how many notes are waiting; on a phone *📤 Send notes* is next to it. The buttons at the bottom of the lists are gone.
- A notes file imported by hand is marked as read, so the shared folder does not apply it a second time.

## 0.33.0 - 2026-12-16

Site photos, notes without passing files by hand, a lighter web viewer for phones and Undo for the coordination work:

- **Photos on site notes**: in the web viewer each issue and clash has a 📷 *Photo* button (the phone camera or a picture). The photo is made smaller (1280 px) and goes with the note; ManageBIM shows it under the issue comment and on the clash (hover 📷 for the full view).
- **Notes without passing a file by hand**: *📤 Send notes* opens the phone's share menu (OneDrive, Google Drive, e-mail...). A notes file that lands in the project's shared folder is applied by itself, once - a status changed afterwards in ManageBIM is not put back by the same file. *Download notes* and *Import site notes* still work.
- **Site updates button** (then in *Coordination* and *Review*): brings the notes, statuses and photos from site onto the issues and clashes - reads the shared folder at once, or asks for the notes file when there is none. The photos of a clash show as thumbnails under the clash list (and in the Clash Map), hover one to see it large; a camera mark next to the clash name tells which clashes have photos.
- **Web viewer**: going back from the *Clashes* tab to the model (or *Show all*) ends the clash view - the last clash no longer stays lit, see-through and marked.
- **Web viewer for phones**: *Share › 📱 For phones* saves the same viewer with a large model simplified to at most 1.5 M triangles (the same shapes, less detail), so a phone turns it smoothly; on touch screens the viewer also draws at a lower resolution.
- **Undo covers the coordination work**: Ctrl+Z / Ctrl+Y now also bring back clash statuses and a deleted clash test, viewpoints (a deleted one with its issue and comments), selection and search sets, measures, grids, levels and moved models or elements - before, only the view, the properties, the colours and the materials were undone.
- **The section box no longer freezes the 2D View and the Clash Map**: moving the box or the cut redrew the edges beyond the cut on every step (about 0.45 s on a medical clinic MEP model) while the whole window waited. They are now computed in the background and the previous ones stay until the new ones are ready: a step takes about 6 ms. The PDF / DWG export still waits for the exact drawing.
- **Reference models measure the frame rate too** (camera still and turning), so a slower 3D view is caught before a release.
- **Consistent status colours**: pass / warning / fail texts in the panels (checks, clash tests, path trace, workflows, Live Link) use one set of colours that follows the theme, so they stay readable on the light and high-contrast themes; small spacing steps evened out.
- **Very large models use less memory again**: a property takes half the room (24 bytes instead of 48). On `BCP-FM.nwd` (39.6 M properties) the peak goes from 8.5 to 7.5 GB, and the open model from 7.3 to 6.3 GB.

## 0.32.3 - 2026-12-16

ReCap scans, far less memory for very large models, and a review that groups clashes:
- **Autodesk ReCap scans (`.rcs`) and projects (`.rcp`)** open directly; a project opens its scans, one model each.
- **Very large models use much less memory**: on `BCP-FM.nwd` (1.3 GB, 39.6 M properties) the peak went from 14.2 to 8.5 GB, and the wait at 99 % from 11.6 to 3.9 s. Closing such a model is quick.
- **Guided review**: elements that take part in three or more open clashes get a "group these clashes" step, and the decisions of every review are kept in the project (*Decision log*).
- **Shared issues**: a change made right after a sync is no longer missed where file dates are coarse (Linux, some network folders).

## 0.32.2 - 2026-12-15

Grids and levels defined faster, and 2D sheets whose labels stay readable:
- **Grids with bays written short.** *Grids › Generate a grid*: the bays of each direction as text, `3x6, 7.5` = three bays of 6 m, then one of 7.5 m. The number of axes is shown next to the field; a wrong text shows the error there and does not generate.
- **Levels: N storeys at once.** *Levels › Add N storeys of h m*, above the highest level (from ±0.00 when there are none).
- **2D plan**: every grid has a bubble at both ends; grids closer than a bubble get theirs one row further out, and the dimensions stay beyond the bubbles.
- **2D section**: level labels a few centimetres apart are moved up with a short leader instead of covering each other; close grid bubbles on top go on two rows.
- **Levels on the sheet are dashed and green** - in the 2D preview, the Multi-view, the PDF and the DWG / DXF (layer `LEVELS`, the markers on `LEVEL_MARKS`) - so they are never taken for an element edge.
- **Nothing falls outside the sheet frame**: the 2D preview, the PDF and the DWG sheet fit the labels, bubbles and dimensions too, not only the lines; the scale of the sheet leaves room for them.
- **The DWG sheet is drawn to its scale** (the 1:N of the title block, in paper millimetres). Before, the drawing stayed in metres on a sheet in millimetres and came out small, in a corner.
- **Shared issues (common folder)**: a colleague's change is no longer ignored when the two PCs' clocks differ, and an issue you changed while a colleague deleted it is kept as "(my copy)" instead of disappearing.
- **Saving a project** keeps the file in its place until the new one replaces it: a save that fails (an antivirus holding the file, a network folder that drops) no longer leaves only the `.bak`.
- **Large E57 point clouds** are thinned while they are read, so a scan over the point budget needs far less memory before it is shown.
- The website workflow uses actions pinned to a commit, and a test covers two properties with the same hash.

## 0.32.1 - 2026-12-14

0.32.0 was never published: two tests that passed only on Windows stopped its build on Linux and FreeBSD. 0.32.1 carries everything listed under 0.32.0, and:
- **Large models no longer wait at 99 %.** The last step before a model is shown removed the near-duplicate properties in a slow way; on a 1.3 GB Navisworks model with 40 million properties it took about a minute, now a few seconds, with the same result.
- The tests no longer depend on the computer they run on (a Windows path, the point cloud settings saved by the application).

## 0.32.0 - 2026-12-11 (not published)

Navisworks files without Navisworks, clashes with images in Excel, and very large models that keep their shapes:
- **Clashes in Excel with images.** Clash Detective › *Excel with images*: one row per clash with its picture, status, severity, distance, both elements, level, position, person and comment, and a summary sheet. Open clashes, the selected rows or all.
- **Coordination objects, headroom and egress are seen with the clashes**, transparent and in the colour you choose (*View › Colours*, or *Colours* in the Coordination objects window). Headroom shows the space that is too low; egress shows the floor that is too far and the way out. They are also in the images of the Dashboard and Excel reports and in the HTML model. Run headroom and egress tests again to get their zones.
- **Headroom** no longer counts a provision for void as an obstacle.
- **AutoCAD / Plant 3D add-in: drawings with references (xrefs)**: every object of a reference is sent on its own, with its class, name and Plant 3D properties, grouped by the referenced drawing. Before, each reference arrived as a single object without properties.
- **AutoCAD / Plant 3D add-in**: the large *Send to ManageBIM* and *Reference* buttons run their command, and Plant 3D gratings are no longer mirrored below the ground.
- **Very large models keep their shapes** (`src/bimc.rs`): a model that does not fit in memory was cut to the same few triangles per element on a coarse grid, which flattened pipes and deformed equipment. The elements are simplified by edge collapse now, and the triangles are shared by size: a machine keeps more than a bolt. Measured on a 659 M triangle model, 21 M kept: 221 s instead of 229 s.
- **Navisworks files (NWD, NWC) open without Navisworks**: the tree, the properties, the colours and the geometry are read directly, on a PC without Navisworks too. Files with an older layout still open through the installed Navisworks. Lines, points and texts are not shown, and a file protected by a password was not tested. The file layout comes from NwcIO (MIT).
- **Reports** list the coordination objects: Dashboard (PDF, Word), clash HTML and clash Excel.
- **Clash Detective**: the counts of each status are buttons that filter the list, a Find box, *Group* and *View* menus instead of two rows of controls, and the status of several clashes at once (right-click).
- **The depth of a clash is measured across the elements**, not across their boxes, so elements placed at an angle no longer look deeper than they are. Run the tests again: some distances get smaller, and clashes that are now under the tolerance become Resolved.
- **2D section view**: a scale bar, *Measure* (two points, with snap to the ends of the lines) and the scale of the sheet, which the PDF now follows too. A PDF on A2, A1 or A0 fills the whole sheet (it used to fill only an A3 corner).
- **Workflow**: a new look, Undo / Redo, search when adding a node, right-click to add, duplicate, an overview of large graphs, the number of elements on the wires, and five templates.
- **Ribbon**: *2D preview* (Home) is now *Draft preview*; *Dashboard*, *Review* and *Health* moved to Coordination; *Workflow* is in Script only.

## 0.31.1 - 2026-12-10

Fixes for lost work found after 0.31.0, and a cleaner point cloud contour. Everyone on 0.31.0 should update:
- **Projects with coordination objects open again.** A `.bimd` that holds provisions for voids, clearance zones or placeholders could not be opened after it was saved. Files already saved this way open too.
- **Save asks before it replaces someone else's work.** When the project file was saved from another window or computer after you opened it, Save offers *Save as*, *Replace it* or *Cancel*.
- **Autosave recovery is safe.** A second window no longer takes the copy of a window that is still running; after two crashes both copies are offered, one at each start; a copy is deleted only once the recovered project has been autosaved again, and a damaged copy no longer lets Save empty the original project.
- **Answers from Revit and Navisworks are no longer lost.** The status and comments of issues wait until their project is opened; a path such as `C:\new` in a comment is no longer broken into two lines.
- **Point cloud in the 2D View**: the contour is drawn in black like the cut of a 3D model, the dots are off by default, and small stray groups of lines are dropped; the PDF and the DXF follow.
- A `.bimd` whose unpacking was interrupted no longer stays damaged, and a published `.bimd` names the textures and drawings that could not be found.
- Two windows no longer overwrite each other's settings.
- The *Restart* button of the AI connection works, and its answers are no longer cut off when another program starts at the same moment.
- Unpacked `.bimd` folders not opened for 30 days are deleted (those made by earlier versions, or used by a saved `.bimr`, stay).
- Updates are downloaded over https only. The setup no longer offers a test installation in the temporary folder.
- For developers: loading times of real models against a baseline (`tests/reference_models.rs`), dependency checks before a release.

## 0.31.0-rc5 - 2026-12-09

Fifth release candidate of 0.31.0 (test build). Saving bugs found in the reviews of rc4, several files at once in the tree, and security updates:
- **Saving while models load no longer empties the project** (`.bimd` and `.bimr`). Ctrl+S, the Save buttons, Publish and *Save and close* are refused until every model and the project state (viewpoints, clash tests) have loaded; *Save and close* is greyed out meanwhile.
- **The previous file is kept.** Before a `.bimd` is replaced, the old one is moved to `ManageBIM\Backups` in the application data folder - nothing is left beside your files. If the copy cannot be made, nothing is replaced; copies older than 30 days are deleted.
- **Save and close waits for a running publish**, then saves again, so the last changes are not lost; the same for "save first" before opening another project.
- **A slow `.bimd` open no longer replaces a project opened in the meantime.**
- **Ctrl+S in a `.bimd` project saves the `.bimd`** (it asked for a new `.bimr`), and after Save As the next Save goes into the new file. *Save and close* stays open when the file could not be written.
- **IFC with many openings no longer exhausts the memory.** A wall cut by many doors and windows could grow to millions of triangles; one 177 MB sample (`FOJAB_Landsarkivet.ifc`) asked for 16 GB and froze the load. Triangles that do not touch an opening are no longer split, and an opening that would make an element grow more than 16 times is skipped (that wall stays whole). That file now loads in 5 seconds; other models have fewer triangles with the same shape.
- **Cleaner look.** Ribbon icons are larger and keep the colour of their category, without the badge behind them; the group cards have no shadow. The view cube is dark with bevelled edges, the top face in the accent colour, and a plain disc with the north under it.
- **IFC elements were missing.** One triangle without area dropped the whole element, without a warning. Now only that triangle is skipped: `FOJAB_Landsarkivet.ifc` shows 10056 elements instead of 8541, `NBU_MedicalClinic_Arch.ifc` 2855 instead of 2608.
- **A model that does not load is no longer dropped from the project on save** (a file not found, a network drive that is off). It is listed in the Project panel, where it can be removed; a `.bimd` is not published without it.
- **Selection Tree**: several files are picked with Ctrl / Shift + click, shown as selected, and removed together from the right-click menu.
- **Security**: SQLite (Plant 3D databases), `serde_json` and `url` updated for published vulnerabilities; the AI connection checks the whole address of a web page that calls it. Building needs Rust 1.89.

## 0.31.0-rc4 - 2026-12-08

Fourth release candidate of 0.31.0 (test build). Fixes and maintenance from the audit:
- **`.bimd` saving, fixed (data loss).** The window opens and publishes `.bimd` files in the background, with code that had drifted from the tested one: after opening a `.bimd`, **Save wrote into the unpacked copy** under `%LOCALAPPDATA%\ManageBIM\Published`, not into the file; a publish that ended after the project was closed made its file the Save target of the next project; and **Save and close** closed the window before the file was written. One code path now serves both, and the window waits for a running publish (it stays open if the publish fails).
- **Large files.** `.bimd` is written and read entry by entry instead of being assembled in memory; E57 is read section by section instead of being copied whole into memory first; a FreeCAD document uses one OpenCascade process for all its objects instead of one per object.
- **One of each.** One ZIP reader / writer (`src/zip.rs`), one STEP text writer (a line break in a converted ifcXML / ifcJSON text is kept; the IFC export now keeps it too instead of writing a space), one colour table for the 2D window and the 3D view (**drawing colours look different in 3D**: now the AutoCAD ones, e.g. colour 2 is pure yellow instead of a softer one; colour 7 stays a light grey), one CAD text routine (rotated texts in the 2D window are no longer a line off), one XML escape, one `curl` runner.
- **Tests and measurements.** New: the OpenCascade worker dies with its parent process, Cancel ends the Navisworks converter, benchmarks for opening a DWG (`examples/dwg_open_bench.rs`) and for drawing texts in 3D. The three tests that passed silently without their sample files are now ignored by default and fail if run without them.
- The developer tools are no longer built with the application; THIRD_PARTY.md is complete.
- **Build and publishing.** CI no longer reports errors for runs that succeed (licence check moved to Linux, format report fixed, actions on Node 24) and tries the FreeBSD machine twice; a pre-push hook catches unformatted new files; a release is published with one command, `tools/release.ps1 -Publish`. New README.

## 0.31.0-rc3 - 2026-12-08

Third release candidate of 0.31.0 (pre-release). Maintenance from the audit:
- **Revit models: real level elevations.** Files opened with the built-in `.rvt` reader had every level at 0.00 (stored in the IFC export, then in the `.bimc` cache), so the level labels in the 3D view all overlapped. The IFC reader now takes a storey's `Elevation` attribute when every placement is at 0 AND the elevations fit the model's z range (± 5 m) — so files that work today, including ones with elevations above sea level, are read exactly as before. Covered by tests (every case tried on the Snowdon Towers samples).
- **Cache reader version now per format.** `READER_VERSION` used to be a single number: any bump invalidated every `.bimc`, including NWD / NWC conversions that take up to an hour through Navisworks. `reader_version(src)` picks the version by extension, so this release's bump to 2 only rebuilds IFC / RVT / DWG / DXF caches on first open (so the Revit levels come out right and the DWG cut-plane marker is picked up without a second read); NWD / NWC / glTF / E57 caches are kept.
- **Updater: no installer is started without a verified SHA-256.** `spawn_download_and_run` used to run the installer when the checksum was missing, so a release without one skipped the check entirely; the format expected was also wrong (`sha256sum`'s "hash  file" line was rejected) and the release pipeline published no `.sha256` files. Now the updater refuses to install a release without a valid checksum (it opens the release page instead), and the CI workflow and `make-setup.ps1` write `ManageBIM-Setup-<v>.exe.sha256` alongside the installer. New tests: parses sha256sum / Get-FileHash / bare hash, runs only on a match, refuses a release without a checksum, refuses the checksum of another file.
- **One reading of a DWG/DXF for overlays and grids, through the 2D reader.** `cad_lines`, `grids_from_cad` and the cut-plane marker used to convert the whole DWG into DXF text and parse it with a hand-rolled parser (`dxf_text_of`, `dxf_doc`, `dxf_entities`, `dxf_pairs`, `struct Ent`, `impl Ent`). They now use the open `acadrust` document directly, and the cut-plane marker found by the 2D / 3D reader is stored in the model's info, so a DWG is placed back on its plane without being read a second time (a DXF without that text is still scanned once for the header comment). Removed 134 lines of DXF-text code. The new overlay reader covers the same entities as the 2D view (splines, closed polylines, blocks with arrays, ACIS/MESH outlines, hatches, dimensions), skips layers that are off and paper-space entities: on `AutoCAD2DSamples5.dwg` the line count goes from 55 k to 618 k and the bounds change from the title-block corner (0.9 × 0.6 m) to the whole plan (94 × 100 m). New DWG test added for the cut-plane marker (`meta_is_read_from_a_dwg_through_the_document`), on top of the existing DXF test and the `dwg_overlay_reads_lines_and_circles` / `grids_import_back_from_dxf` integration tests. Overlay and grid import run on a background thread, so the window stays responsive while a large drawing opens. The 3D view draws at most 300 000 overlay lines at once, counting only those inside the view, and says so when an overlay is larger.
- **One CI workflow.** `build.yml` was a near-identical copy of `ci.yml` — both ran the full Windows / Linux / FreeBSD build and test matrix on every push (double the CI minutes) and both created a GitHub release on a version tag, so a tag produced two competing releases. `build.yml` is removed; `ci.yml` (the maintained one: draft release first, per-platform assets, timeouts, OCCT cache, the SHA-256 step) is the only workflow. Inline certificate signing lived only in `build.yml`; it is redundant with `tools/build/build-release.ps1 -RequireSign` and only ran with a secret that is not set.
- **One CSV reader.** All four CSV parsers (`ifc_map` read byte by byte and broke on diacritics, `timeline` split by `split(';')` without quoted names, `classification` had its own, `tables::csv_rows` was correct but separate) replaced by a shared RFC 4180 reader (`crate::csv`) with explicit tests for diacritics, quotes, the separator inside a quoted field, multi-line fields, Windows line ends, a UTF-8 BOM, the separator guess and the auto detection used by Excel / XLSX. The other items from the duplicates list (XML escape, STEP string, curl, ZIP, CAD text, colour palette) are still open.

## 0.31.0-rc2 - 2026-12-08

Second release candidate of 0.31.0 (pre-release). Everything from rc1, plus:
- **Editable report templates** (Dashboard › *Template*): choose which sections the PDF / Word report has and their order (drag a row by its handle, or ▲ ▼), and set the report title, subtitle, company (page header), *prepared by*, a footer line, the accent colour and a logo (PNG or JPEG, on every PDF page and on the first Word page). Several templates can be kept (*New*, *Duplicate*, *Delete*); they are saved in the user settings, so a company template works in every project. *Preview PDF* writes a quick PDF with the current data. The Standard template gives the usual report; sections that are switched off are not captured, so a short report exports faster. Covered by tests (order, switched-off sections, texts, accent, logo stored once and drawn on every page, old or hand-edited templates).
- **Smooth interface size**: changing the size (`− 100% +` in the ribbon *View* tab or in Settings, or **Ctrl+-** / **Ctrl+=** / **Ctrl+0**) now glides to the new size in 0.2 s instead of jumping. egui's own keyboard zoom is off: it changed the scale for one frame before the setting put it back, a visible twitch. With *Reduced motion* the change is instant. Covered by tests, frame by frame on a real egui context.
- **Ribbon icons**: every command has a category colour (a test fails if a new command is added without one); the glyph stays white on the dark themes and keeps its colour on the light theme (it was white there and nearly invisible). Two-line labels no longer touch the icon badge, and the active button (e.g. *Select*) no longer draws a line across its label.
- **Report layout**: the *Depth mm* column of the priority table no longer runs into *Item A*, and a section heading is never left alone at the bottom of a page.
- **Checked**: the three add-ins build for every supported version (Revit 2023 - 2026, AutoCAD / Plant 3D 2021 - 2025, Navisworks 2022 - 2026); the Revit 2025 sample projects open with the built-in reader with their levels, categories and properties (the geometry of many elements is still approximated by boxes - a limit of the `rvt` reader, also in its latest version; the add-in export keeps the exact geometry).
- Full test suite passes, no clippy warnings; complete installer built with `-RequireComplete`. **Unsigned**.

## 0.31.0-rc1 - 2026-12-07

Stabilization of 0.31.0 (pre-release). Everything from 0.31.0 below is included, plus:
- **2D CAD preview** resized correctly (fills the window, pan and zoom preserved); **Bring into 3D** imports the drawing with all layers directly, no layer dialog.
- **Single-file cache**: the reader stamp and drawing lines/texts are stored in an `MBXT` trailer inside the `.bimc` file — no more `.bimc.meta` / `.bimc.lines` sidecars next to models; old sidecars are still read.
- **Private mode** and **Clear recent on exit** to avoid leaving local traces when opening files.
- **Ribbon** tabs are text-only, aligned and professional.
- Focus / zoom / properties verified via MCP with several 2D and 3D files open at different positions.
- Full test suite passes; complete installer verified with `-RequireComplete`. **Unsigned** — code signing needs a certificate.

## 0.31.0 - 2026-12-10

First stable release of the 0.31 cycle. It is built from the fifth release candidate; everything in `0.31.0-rc1` to `0.31.0-rc5` below is part of it. The installer is **unsigned** (Windows SmartScreen may ask for confirmation). To go back to 0.30.26 see `docs/ROLLBACK.md`: projects, caches and settings stay valid.

**Design & polish** (the first release of the 0.31 cycle):
- **Theme follows the operating system**: Settings › Appearance › *Follow the operating system* switches light / dark without a restart (the OS value is cached, the Auto theme follows it live).
- **Interface density**: Compact / Comfortable in Settings › Appearance - more room for the model, or larger hit targets.
- **Command palette by frequency**: the RECENT group sorts by how often a command was run, then by recency.
- **Keyboard cheat-sheet**: `Shift+/` (`?`) opens the shortcut list, the same list as F1's Help group.
- **Task layout presets**: one-click Coordination / Drawing / Review panel arrangements in Settings › Workspaces, built from scratch and independent of the saved workspace slots.
- **Accessibility**: a visible focus ring (WCAG AA), reduced motion (animations off) and selectable labels for screen readers, all in Settings › Appearance.
- **IFC user tabs → PropertySets**: custom property tabs can be mapped to named IFC PropertySets on export (BIM › Map classes), with the rule kept with the project.
- **DWG/DXF layer filter**: choose which layers to import before opening a drawing; works in the 2D preview too (`cad2d::load_with_filter`, `get_layers`).
- **Installer completeness**: `ManageBIM-Setup-0.31.0.exe` is built with the application, the OpenCascade runtime, the ambientCG PBR library, Intel OIDN, Mesa llvmpipe and the Revit / AutoCAD-Plant 3D / Navisworks add-in installers. `tools\build\make-setup.ps1 -RequireComplete` refuses to package if any component is missing; the OIDN / Mesa paths were corrected to `tools\third_party`. This build is **unsigned** - code signing still needs a certificate (see `tools\build\build-release.ps1`).
- **Developer experience**: `lto = false` for the test profile (tests no longer spend minutes linking), and the release scripts now point at their real locations under `tools\build\` and `tools\deps\`. Verified 0.31.0: the full test suite passes, the silent install places every component, and the MCP / UI / Ray Trace / Dashboard / 4K render smoke tests pass; the AutoCAD / Plant 3D 2025 add-in passes its headless round trip, and the Revit / Navisworks 2025 add-ins install into their detected versions.

## 0.30.25 - 2026-12-04
- **Interface polish**: a new application bar with the ManageBIM mark, the open project as a chip and the actions grouped on the right; the ribbon tab strip gets a hairline and a rounded accent underline on the active tab; the status bar is drawn as its own surface; the setup wizard has a title strip, a rounded banner and a cleaner component list. The **Start** button moved from the ribbon into the application bar, above the ribbon.
- **Revit models opened directly** (`src/rvt_import.rs`): a `.rvt` file is read by the built-in pure-Rust `rvt` reader, with no Revit installation: the project is exported to IFC (types, names, levels, properties) and loaded by the normal IFC reader, with the glTF export as a fallback (geometry and colours) and the installed Navisworks as the last resort. The file dialog offers *Revit model (built-in reader)*.
- **Levels and grids from a model are editable**: the Level & Storey Manager and the grid editor show the levels / grids found in the loaded models (IFC `IfcBuildingStorey` / `IfcGrid`, the `~levels` / `~grids` metadata, or the storeys derived from the elements) with per-row edit and delete, *Edit the model's levels / grids* (a copy becomes yours) and *Remove all*; the model itself is never changed.
- **Workflow, 19 nodes and `.rhai`**: added Count, Limit, Sort, Expand type, Zoom, Colour, Clear colour, Section, Viewpoint, Export CSV and Show all to the original Find / Filter / Set property / Select / Hide / Issue / Report, with a topological run order, a richer example graph and a **Rhai** button that exports the graph as a `.rhai` script (the scripting module runs the same functions).
- **Visual styles**: Realistic, Shaded, Concept, Hidden and Wireframe now differ clearly also with materials assigned - saturated flat materials for Shaded, a warm clay for Concept and near-white ink lines for Hidden.
- **LandXML, completed**: parcels, alignment profiles, plan features / feature lines, pipe networks (circular, elliptical and rectangular pipes) and pipe structures (manholes / inlets as circular or box solids) are read too, not only surfaces and COGO points; units are converted to metres and the file is scanned as a stream.
- **Installer**: rebuilt with the application, OpenCascade, the denoiser, the software OpenGL fallback, the PBR library and the Revit / AutoCAD-Plant 3D / Navisworks add-ins.

## 0.30.26 - 2026-12-05
- **Background loading for DWG/DXF**: `load_any` dispatches DWG/DXF to background tasks via `std::thread::spawn` + `mpsc::channel`, like `nwd2bimc` and cad2d 2D window; UI thread is never blocked during drawing load.
- **Background `.bimd` publish/open**: `publish_bimd_bg()` / `open_bimd_bg()` now run the publish/open logic in a separate thread with progress reporting; `poll_bimd_jobs()` checks results from the main loop.
- **E57 streaming read (TODO)**: noted in `src/e57.rs` that `read()` currently loads the entire file into memory with `std::fs::read`; incremental/page-by-page streaming is a planned future improvement.
- **Version bump**: `0.30.26` in `Cargo.toml` and `installers/setup/Cargo.toml`.

## 0.30.24 - 2026-12-04
- **LandXML import** (`src/landxml.rs`): `.landxml` / `.xml` files from Civil 3D, OpenRoads, 12d Model and Trimble open with TIN surfaces as meshes, alignments (horizontal geometry + vertical profile) and plan features / feature lines / parcels as 3D lines, pipe networks (circular, elliptical and rectangular pipes, plus manholes / inlets as circular or box structures) as solids and COGO points as markers. Units (metric / imperial, linear and angular) are converted to metres, coordinates are read as Northing, Easting, Elevation, and the file is scanned as a stream so a surface with millions of points does not become an XML tree in memory. Properties, warnings and a clear error for a non-LandXML `.xml` are included; tests in `tests/formats.rs`.
- **Safety (from the 0.30.23 audit)**: a crafted `.bimd` can no longer write outside its folder - paths that are absolute, contain `..` or carry a drive / UNC prefix are rejected (`packed_rel`, test `app::project::bimd_path_tests`); the OpenCascade workers join a Windows job with `KILL_ON_JOB_CLOSE`, so they end with the application even after a crash; a cancelled Navisworks conversion kills `nwd2bimc` instead of leaving Navisworks running; the STEP / IFC parser stops at 64 nested values instead of overflowing the stack (tests in `step.rs`).
- **Coordinates far from the origin**:
  - **Stray elements warning**: a model whose few elements (fewer than a quarter) lie farther than 1 km and 10 times the 75th percentile distance from the median element centre gets a warning when it is loaded - such elements (BCP-FM: 31 elements 300 m - 1.7 km from the building) stretch the whole view and the clash tests. The warning names how many and how far, and the model properties show it too. Test `model::stray_tests`.
  - **The model back at its file coordinates**: a model placed at the project origin (another coordinate system) shows a *File coordinates* button next to *Edit coordinates*; it moves the model back to the position it has in its file so it lines up with the other models, and says how coarse the 32-bit view is that far out (0.1 m at 650 km, 1.2 mm at 20 km).
  - **32-bit check of the readers and writers**: the glTF reader applies the node transforms (the scene hierarchy, where the survey grid is kept) in 64-bit before the model is built, the FBX reader gives 64-bit coordinates; glTF and FBX write 32-bit positions by format, which is exact for the local coordinates every model is stored in.
- **Issue round trip with Revit**:
  - **Comments typed in Revit**: after an issue is shown, *Issues* asks for a status and an optional comment; the comment is added to the issue in ManageBIM (a comment is never added twice) and a comment can be sent without changing the status.
  - **The status of every issue at once**: new *Return all issues* command (Coordinate menu) - one status (In progress / Resolved / Closed) and an optional comment for all the issues of the project, for the coordination meeting.
  - **A list of what changed**: the Viewpoints / Issues panel shows *Changed in the last update* - every issue updated by an add-in since the last read, with its new status, source and comment.
- **Model health as a product**:
  - **The project's own rules count**: every enabled Model Checker / IDS rule is a health check (weight 5 by default), so a model that does not meet the project's required properties loses points; the health cache follows the rules and the Excel report lists the rule checks.
  - **Health history chart**: the score over time of each model is drawn as a line chart (0 / 50 / 100 grid) next to the numbers.
  - **Comparison between two projects**: *Compare with project...* reads the last health snapshot of another `.bimr` and shows this project's score next to it, model by model, with the difference and the grade.

## 0.30.23 - 2026-12-03
- **OpenCascade in its own process** (`src/occt_worker.rs`): STEP, IGES, BREP files and the 3D solids of DWG drawings are read and meshed by `ManageBIM.exe --occt-worker`, a hidden copy of the application that talks through its standard streams. A damaged file that crashes OpenCascade, a solid that hangs it, or noise on the pipe now ends only the worker: the file reports an error (or, for DWG, the solid is skipped with a warning) and ManageBIM goes on. Time limits, Cancel, a pool of up to 6 workers for the solids of a drawing and the kill-on-exit of the workers are covered by `tests/occt_worker.rs` (13 tests, with crash / hang / garbage / truncation injected into the real workers); the model comes back byte for byte as the in-process reader gives it. The local test installer now carries the OpenCascade runtime (`tools\build-occt.ps1` once).
- **STEP / IGES / DWG properties**: STEP parts bring their **material** (name, description, density in kg/m³), **volume, surface area and mass** (from the file, else measured on the solid), the **user attributes** the file carries (text, real, integer - `STEP attributes`) and the product data (`STEP product`: id, name, description). The materials are read from the properties that really are materials (`material property` / `material name` / `density`, kg/m³ with the right exponents, or the g/cm³ OpenCascade writes) - OpenCascade itself takes any attribute for the material of a part. Volume / area / mass are shown for IGES and BREP parts too (from the geometry). The values are found by the Model Checker, IDS (Material facet, Quantities) and are written to the IFC export. For DWG, the **XDATA** of every object (Civil 3D, pump catalogues, company add-ins) comes back as `XData <application>` properties - checked on a written and re-read DWG (`tests/dwg_xdata.rs`). What Civil 3D keeps in its own object types (AEC property sets, extension dictionaries) is not read yet. Tests: `tests/cad_properties.rs` (`props.step` and `props_si.step`, generated with OpenCascade by `tools/occt-fixtures.cpp`).
- **Sets → IFC** (BIM › Map classes › *Sets → IFC*): a set (search or selection set) can be exported as other entities - its own IFC class (or *Not Exported*), a new name built from `{Name} {Type} {Level} {Model} {GlobalId} {n} {n3} {Property} {Pset.Property}`, an IFC type, and extra properties (`Pset_DoorCommon.FireRating = EI60`, a classification as `Classification.Uniclass 2015 = EF_25_10`). The first rule from the top whose set contains the element wins; a preview shows the first elements; the rules are saved with the project and the model itself is not changed. The old name is kept as `ManageBIM › Source name`; a property of the rule replaces the element's own of the same name. A class the exporter cannot write correctly (for example IfcBuilding) becomes a proxy instead of an invalid entity.
- **IFC export verified against the IFC4 schema** (`tests/ifc_export_validation.rs`, 7 tests): every entity and attribute count, every reference, ASCII-only STEP text with correct escapes, unique GlobalIds, the spatial structure, a round trip of names, classes, levels, properties and geometry, and all the view definitions. It found and fixed three real errors: `IfcCartesianPointList3D` was written with two attributes (IFC4 has one), an element set to *Not Exported* left its placement and shape behind as orphan entities, and a GlobalId whose first character is outside 0-3 (not a valid compressed GUID) was written as it came.
- **IDS 1.0 checked against the specification** (`tests/ids_conformance.rs`, 13 tests): `minExclusive` / `maxExclusive` are really exclusive (they were read as inclusive), `length` / `minLength` / `maxLength` are checked, a restriction that is not understood (`whiteSpace`, ...) is reported and never passes silently, `partOf` a storey is checked (other relations are reported), the applicability's `minOccurs` / `maxOccurs` make a specification required (it fails when it covers nothing), optional, or prohibited (every element it covers fails) - shown in the results, the Excel report, the MCP tools and the command line - and the `.ids` file written by ManageBIM keeps all of it when read back.

## 0.30.22 - 2026-12-03
- **Workflow: lists from the model, a Selection node, a library, zoom**: the Type, Level and property-rule fields have a small arrow that opens the lists of the loaded models - the IFC types and the levels with their element counts, the properties, and the values of every property with up to 200 of them - to check one or several (`IfcWall; IfcDoor`, `Fire Rating = EI60; EI30`). A new **Selection** node takes the elements you selected in the model with the mouse (kept by GUID, so it survives a new version of the model) and starts a workflow from them. **Save** puts the workflow in the library (the `Workflows` folder next to the scripts), **Save as…** in any folder (`.mbflow`), **Library** reopens one; a damaged file is repaired (links to missing nodes dropped, missing parameters filled in). The canvas pans (drag the background) and zooms (mouse wheel around the pointer, − / + / Fit); the nodes sit in an egui Area so their buttons, lists and wires take the clicks (checked with the mouse in the installed application), with the widgets of the nodes scaled with it. The Script tab of the ribbon has a Workflow group: Workflow, Run, Library. Tests in `workflow::tests` (lists, several values, the Selection node, the file); checked in the application on Block A.
- **Path trace: Cancel stops at once** (`src/pathtrace.rs`): after Cancel the render still ran the denoiser (Intel OIDN, which cannot be interrupted and takes tens of seconds on a 4K image) and, on the processor, finished the whole sample in progress (minutes at 8K) - the button seemed to do nothing and the program looked frozen. Now a cancelled render keeps the image it has and does not denoise; the processor render looks at Cancel and at the time limit between bands of 8 rows (the finished rows of the interrupted sample are scaled so the image has no bias), and the window shows *Stopping…* with the button off. A 4K render on the graphics card stops 0.24 s after Cancel (checked in the application: `MANAGEBIM_TEST_PT_CANCEL=<s>`); test `cancel_stops_inside_a_sample_and_keeps_an_unbiased_image`.
- **Workflow (prototype)** (`src/workflow.rs`, Workflow button, window on the Home tab): a canvas of nodes for the routines of a coordinator. Seven nodes - *Find* (type, level, name, a property rule), *Filter* (keep the elements that match or not), *Set property*, *Select*, *Hide / Isolate*, *Create issue* and *Report* - connected with wires (drag from the right dot of a node to the left dot of the next; click a left dot to remove the wire); the parameters are written on the node and each node shows its result. A rule reads `Property = Value`, `!=` or `~` (contains); `Level =` finds the elements that have none. **Preview** runs the finding and the filtering and says what each action would do without touching the model; **Run** does it (properties, selection, visibility, issues). The graph is saved in the project; the *Example* button builds the walls of Level 2 -> select + issue + report. A loop or a second input is refused, a node without its input or with a bad rule reports it. The logic is free of the interface (`Host` trait) and tested on a fake model; checked in the application on Block A (21 walls -> 7 on Level 2 -> selected, an issue created).

## 0.30.21 - 2026-12-02
- **Point clouds in the 2D section as a contour** (`src/cloud2d.rs`): the points that the cut plane crosses become straight lines with closed corners (walls, columns, edges), curves as simplified polylines, and the dots stay under them so the drawing stays readable where no contour is found. Lines are found with a deterministic RANSAC on a grid of the slab (the cell follows the density of the scan, noise cells are dropped, a piece counts only when enough of its length is occupied), refined by least squares and cut where the wall is interrupted. Only the 2D section draws the lines (layer `CLOUD_LINES` in the DWG, blue in the PDF); the Multi-view and the Clash Map keep the dots. Settings › Sections & export › *Point clouds in the 2D section*: slab thickness (1 - 300 cm: a thin slab is the exact cut, a thick one the footprint), line tolerance, noise filter, lines / dots. The drawing is cached by the cut and the settings. Checked on three real scans (a 33 M point terrain scan: 70 lines in 0.1 s; an MX60 mobile scan of 23 M points: 204 lines in 0.2 s); `examples/cloud2d_bench.rs` slices a scan and writes a picture.
- **Assistant-guided review** (`src/review.rs`, Review button, Assistant review window): nothing changes until you approve it. An AI assistant connected through the AI connection works through ready-made flows (MCP prompts *review_level*, *fix_critical_clashes*, *model_health_review*) and proposes every change with `propose_step` (title, why, elements, the action to run); you look at the elements, add a note, approve or reject each step, and ManageBIM runs only the approved ones. While a review runs, the tools that change the model are refused when the assistant calls them directly. New tools `get_step_status`, `get_model_health`, `create_issue`.
  - **Without AI, offline**: the same window proposes steps from the rules of the application - *Critical clashes* (the open critical clashes, the deepest first, each marked Active with the recommendation of `clash_advice` in its comment), *Model health* (an issue for the author of every failing check, the ones that cost the most points first) and *Review the level* (both, for the elements on a level). Approve all, End review, Show elements.
- **Web viewer with issues and viewpoints for the site**: the exported `.html` now carries the issues and viewpoints of the project - an *Issues* tab with status and priority chips, a status filter, a click that restores the camera, the hidden elements and the highlighted ones, and on a phone a full-screen Issues list. **The markups come too**: every markup drawn in Review (cloud, text, arrow, line, rectangle, ellipse, freehand) is drawn over the viewpoint, with its colour and width, at the viewpoint's camera and field of view, so it sits on the same element as in ManageBIM (checked in a browser: the cloud lands within a pixel of the projected element); it disappears when you move the view and comes back when you open the issue again. **And the clashes**: a *Clashes* tab with the clashes of every test (status and test filters, open ones by default), a click that frames the two elements in see-through with a red mark on the clash point, and notes / a status for every clash, imported back into the Clash Detective (the status and a line under the comment). On site a person adds notes and changes the status (kept in the browser) and downloads `site-notes.json`; **Export › Import site notes…** in ManageBIM puts the notes and the status on the issues (by the issue GUID, a note is never added twice). Tests in `tests/model_check.rs`; the viewer checked in a browser, desktop and phone layout.
- **Models far from the origin keep their precision**: every model is stored in 32-bit local coordinates around the project origin, so a second model in another coordinate system (a national grid millions of metres away) was half a metre coarse (a float resolves 2 mm at 20 km but 0.5 m at 6 500 km): the geometry jittered and the picking, sections and clash points were coarse. A model whose centre is farther than 20 km from the project origin is now placed at the origin (`placement_origin` in `src/model.rs`, used by the loader); it keeps its shape to 0.1 mm, its properties show *Placed at the project origin* with the real offset, and a message tells you. A model that is alone, or near the others, is not moved; a survey-grid model loaded first is exact as before. Tests `tests/far_coordinates.rs` (the old way's 0.5 m error, the exact placement, clash points exact to the millimetre at 1 000 km).
- **Dynamic Dashboard with filters** (`src/dashboard.rs`, `src/ui/dashboard.rs`): a filter bar on top - search (the clash, its elements, the group, the person, the comment, the recommendation), test, location, responsible, model, and colour chips for the status and the severity with their counts. Everything on the page follows the filter at once: the indicators (health, resolved %, critical open), the clash table, the suggestions, the priority clashes, the breakdowns and the issues. A click filters too: on the clash indicators, on a test name, on a row of *Open by responsible / location / models*; a second click clears it. *Showing X / Y clashes* and *Clear filters*.
  - **The PDF and Word reports follow the filter**: only the filtered clashes and viewpoints, with the figures recomputed, and a line on the first page that says what the report is filtered by. Only the clashes that pass the filter are photographed for the report.
  - **The right picture on every clash**: a filtered row keeps its position in the Clash Detective and its own capture (the picture is attached to the full summary first, the filter narrows it afterwards) - tests `dashboard::filter_tests::a_filtered_row_keeps_its_own_image_and_position` and the end-to-end check `tools\test-dashboard.ps1` (now also verifies that every capture is in the PDF byte for byte, with and without a filter: `-Filter "status=New;text=Stair"`).
- **Issue round trip with Revit and Navisworks**:
  - **A fix closes the issue**: when a model is refreshed, or sent again from Revit / Navisworks, every Open or In Progress issue whose elements were moved, modified (geometry to the millimetre, or properties) or removed in the new version becomes *Resolved*, with a comment that says what changed ("Duct 42 moved 300 mm"). Elements are matched by GUID; an issue that is already Resolved or Closed is never touched, and the same two versions never close an issue twice. Setting *Resolve issues when their elements change in a new version* (Settings › Sections & export), on by default.
  - **The status comes back**: new **Return issues** command in the Navisworks tab - the status (New / Active / Resolved / Approved = Open / In Progress / Resolved / Closed) and the comments added to the Saved Viewpoints that came from ManageBIM are sent back and set on the issue (a comment is never added twice). In Revit, *Issues* now asks for the status after showing the issue (In progress / Resolved / Closed) and sends it back. The add-ins write `Return\issue-updates.txt`, ManageBIM reads and deletes it.
  - Tests: `tests/issue_roundtrip.rs` (moved / modified / removed elements, already closed issues, the same version, the setting off, the returned updates); the Navisworks side verified headless (Issues → comment with status → Return issues → the returned lines).
- **Model health** (`src/health.rs`, Health button next to Dashboard): a score 0-100 and a grade A-E for every model, from the checks that need no rules (without level / name / classification / material / geometry, degenerate geometry, duplicates, duplicated GUID), each with a weight (the weights add up to 100); the project score weighs the models by their elements. The window explains the calculation, lists the checks with their failing elements and compares with the last snapshot ("+9 points, 40 fewer: without level"). A snapshot is kept in the project file automatically when a model is sent again, or with *Save snapshot*. Export to Excel (Models, Checks, History, Method), also in the Dashboard (indicator, card, PDF / Word table, filter by model). Tests in `health::tests` and `dashboard::tests`.
- **Navisworks - Send selection sends the whole element**: a node inside an element (a solid, a part of a family instance) now sends the element it belongs to, with its properties, like the full export (an assembly of more than 50 geometry nodes is still split into parts). Verified: 40 selected leaf nodes of `Architecture.nwc` are identical to the same elements of the full export.
- **Revit add-in: Levels and Walk path** (Coordinate menu, and in the ManageBIM window): *Levels* creates the levels sent from ManageBIM that the project does not have (same elevation in shared coordinates, to 10 mm; named as in ManageBIM) and, if you want, a floor plan for each - after a confirmation, in one step. *Walk path* turns the walk path drawn in ManageBIM into perspective 3D views along the path (equal distances, eye height, looking forward; at most 60; a walk with the same name is replaced - the Revit API cannot create a Walkthrough). Tested in Revit 2025 (`tools	est-addins.ps1`, rolled back).
- **Live Link starts from the add-in**: turning it on in Revit or Navisworks turns it on in ManageBIM too (the add-in keeps `Sync
evit.on` / `navis.on` fresh while it runs; a link turned off in ManageBIM stays off). Before, ManageBIM had to have *Sync selection* on as well, otherwise a selection made in Revit was neither selected nor zoomed in ManageBIM, and the other way round.
- `examples/bimc_bounds.rs` prints the world bounding box of a .bimc, the float resolution there and the elements far from the bulk of the model (BCP-FM: 31 elements 300 m - 1.7 km from the building stretch its box to 2 km).

## 0.30.20 - 2026-12-02
- **Models that do not fit in memory open anyway** (`src/bimc.rs`): a chunked .bimc over the memory budget (about 120 bytes per triangle, at most 45 % of the free memory, 4 - 60 M triangles; `MANAGEBIM_TRI_BUDGET=<millions>` changes it) is simplified WHILE it is read, so the whole model is never in memory: a first light pass counts the triangles of every element and finds the cap C so that sum(min(triangles, C)) fits; the elements above C are reduced by vertex clustering (finest grid within the cap, mean position per cell, the colour of the first source triangle), in parallel. Names, GUIDs, levels, properties and positions are unchanged, small elements are not touched, nothing is written back (a simplified model is never saved as the cache), and a warning says what was done. `BCP-FM.nwd` (730 123 elements, 659 M triangles, a 1.5 GB .bimc): 29 M triangles loaded, read in 87 s, 9.2 GB at the peak - before, it could not be opened. The Navisworks conversion is now kept as the full-detail cache next to the NWD (the next open does not convert again). Tests in `bimc::budget_tests`.
- **Point clouds in the 2D View and the Multi-view** (`cloud_contour` in `src/app/grids.rs`): the points in a 5 cm slab around the cut plane are drawn as dots on the `CLOUD` layer (one dot per 1 cm cell, up to 400 000) - the contour of what the plane cuts, no hidden lines; the preview windows draw them as dots, the DWG / PDF export carries the layer. Projects without a point cloud draw exactly what they drew before (the mesh cut, edges and hatch are not touched; the Clash Map has no cloud). Test `point_cloud_contour_dots_in_the_2d_view`.
- **LAS / LAZ are streamed**: the file is read in blocks of 262 144 points and only the kept points (one in `stride`) are stored - neither the file nor the decompressed points are held in memory. `G_Sw_Anny.laz` (33 M points): peak memory 2 454 -> 1 174 MB, same result (streamed vs in-memory test for LAS and LAZ, truncated files never crash); allocations are checked, so a lack of memory is an error message, not an abort.
- **Interface**: the *Groups* menu moved next to the search box (top bar); a *Start* button (house) takes the place it had, goes to the start page and becomes *Back* to return to the model (Esc too); the *File* menu is narrower and cleaner - sections (Models, Project, Share, Application), vector icons, shortcuts on the right.
- **Navisworks: Send selection** (new button in the ManageBIM tab, next to *Send to ManageBIM*): select what you need - a level, a discipline, an area - in the Selection Tree or the 3D view and send only that into ManageBIM (geometry, colours, all properties, GUIDs; the same Inbox, a second send updates it live). A selected item below an object is its own element, a selected layer / group sends its objects, an item whose ancestor is also selected is not sent twice. For a very large model this is the simple way in: a 2-group selection of the 1.4 M triangle stadium = 945 k triangles in 3 s instead of 7 s, byte-for-byte the same elements as in the full export (`examples/bimc_compare.rs`: 5 635 of 5 635 identical).
- **Very large Navisworks models no longer freeze the import** (`navis-addin/NwExporter.cs`), measured on a 1.3 GB NWD (2 062 326 nodes, 660 million triangles):
  - **Streaming export**: Navisworks gets slower with every live `ModelItem` / property object. The old export kept every object and geometry node until the end and dropped from 9 000 to 600 nodes/s - the import looked frozen for over an hour before any geometry was read. Now each object is exported as soon as its subtree is walked and every Navisworks object is released at once (walking the whole tree takes 0.8 s).
  - **Geometry through the COM vtable** instead of `dynamic` / IDispatch (paths, fragments, matrices) and the vertices read straight from their interface pointers (no managed wrapper per vertex); an instance cache so shared geometry is not enumerated N x N times. `ice stadium.nwd`: 54 s -> 7 s with a byte-identical .bimc; BCP-FM: ~550 000 triangles/s.
  - **A real progress bar**: a fast first pass counts the nodes and the triangles, so the progress shows "triangles done / total" instead of staying at 0 % while the structure is read.

## 0.30.19 - 2026-12-02
- **Large point clouds open**: a LAZ whose decompressed points exceed 1 GiB was refused as a "damaged header" (a 218 MB scan with 33 M points = 1.1 GB). The ceiling is 3 GiB now (the 20x-file-size guard against damaged headers stays); that scan opens in 14 s. Tests for both cases.
- **Recent list**: the same file reached as `C:/x` (command line) and `C:\x` (dialog) was listed twice; it is one entry now (test `tests/recent_files.rs`).
- **Open dialog**: the first filters are *ManageBIM models (BIMC, BIMD)* and *ManageBIM project (BIMR)*, then All supported models and the rest.
- **Clash Map issues**: *Issue* button next to SwitchBack creates an issue from the selected clash (camera, the two elements, position); the Clash Map shows it as a **flag** (colour = priority, hover = name / status / priority, click selects its elements) and the legend counts them (*Issues n*). SwitchBack issues appear too. No ACC connection yet.
- **Markups are flags on the Clash Map, fixed like the clashes**: a viewpoint with markup (redlines) is shown as a flag at the point its saved camera looks at; it never moves when you orbit, or pull the section cube - it follows the same cut rule as the clash dots (hidden above the top plane), is part of the map bounds, and clicking it only marks it in the Viewpoints list (nothing of the live view, the section or the markup is touched). Test `a_markup_is_a_fixed_flag_on_the_clash_map`.
- **Click a markup flag to see it in 3D**: on the Clash Map a click on a flag takes the 3D view to the camera saved in that viewpoint and shows its markup with the text, the viewpoint name / status / comment and its elements, exactly as saved. Read-only: the viewpoint and the Clash Map section are not changed.
- **Dashboard: since the last run** - a card with the clashes new / still open / resolved against the previous run of each test (`last_delta`, test `clash_run_reports_the_change_since_the_previous_run`).
- **NWD / NWC / RVT first open** says in the progress text that Navisworks is converting and that the next open comes from the cache.
- **Fuzzing found a real defect in the .bimc reader**: the delta-coded vertices and triangle indices were added unchecked, so a corrupted file overflowed (a panic in debug builds, silent wrap-around in release). They are checked now and a damaged file gives "Bad vertex delta" / "Bad triangle index" (two tests).
- **Fuzzing on Windows**: `tools\fuzz.ps1` finds the Visual Studio ASAN runtime (the target exited with 0xc0000135) and passes the time limit correctly.
- Measurements: `examples/draw_bench.rs` (culling 13 ms for 12 M triangles), `examples/las_bench.rs`.

## 0.30.18 - 2026-12-01
- **Clash Map: top-down cut plan** - the plan is cut at the top of the Clash Map cube and always shows everything seen from that plane looking down (visible edges, 1 m below the storey floor so the floor slab is drawn), whatever the 2D View window is set to. The cut starts like a floor plan (1.2 m above the level) and always above the selected clash.
- **Cut = the cube's top plane**: the plan is the Top view cut at the green top face of the Clash Map cube (like the 2D View, with the clashes); pull the cube's top arrow down in 3D and the plan and the clashes below it follow (redrawn about 3 times a second while dragging, once more when it stops). The toolbar shows the cut height; the slider was removed. The cut can go up to the top of the model, not only to the storey top.
- **Green Top plane**: while the Clash Map is open the 3D view shows the cube's top face in green (its own highlight).
- **The 2D View window is not touched**: the Clash Map has its own projection cache (the two windows no longer overwrite each other's every frame), no longer writes the 2D View cut height (`section_cut_offset`), never changes its face (`cad_view`, `cad_view_pos`) or its edge settings, and only hides its green plane while the map is open. Test `clash_map_top_down_plan_leaves_the_2d_view_untouched`.
- **Start page**: "Got it" on the first-run dialog now closes it; welcome cards are centred; from a model, a "Back to <model>" button (also Esc) returns to it, and opening another file from the start page opens it in a new window. The brand card no longer overlaps the back button.
- **Diagnostics**: `crash.log` now records the OS and architecture; Help has "Open crash log" and "Diagnostics (save and open)" (version, system, open models) - local only, nothing is sent.
- **C1 measured (not changed)**: new `examples/draw_bench.rs` times the viewport culling (`draw_lists`) on synthetic models: 200 000 elements / 2.4 M triangles = 2.5 ms; 1 000 000 elements / 12 M triangles = 13 ms (LOD drew 0.57 M of them). So the CPU side is not the bottleneck at this size; instancing / occlusion culling are not implemented and the GPU draw time was not measured.
- **Robustness**: the corrupted-file test was run with 300 random corruptions (no panics).

## 0.30.17 - 2026-12-01
- **Navisworks Live Link for Revit NWC models**: Revit models in Navisworks carry no GUID at all, so a model exported from Navisworks had elements without an identifier and the Live Link files were empty - nothing was selected either way. ManageBIM and the Navisworks add-in now also match on the Revit element id of the source file (`eid:<file>#<element id>`, `sync::element_key`). Verified on the Navisworks sample `Architecture.nwc` with the selection ManageBIM sends from an exported `.bimc` (4 found, selected and zoomed) and added to `tools	est-addins.ps1`.
- **Clash Map window**: the Project clearances header was one long line that did not wrap, so the details panel - and the whole window - grew wider and could not be made narrower; the header is short now and the details panel can no longer be widened by its content.

## 0.30.16 - 2026-12-01
- **Code review before the release**: the test hooks that save a file and exit (`render`, `dashboard-export`) now run only in their own test (`MANAGEBIM_TEST_WINDOW`), so an output variable left in the environment can never close a normal session; opening or creating a project while the Clash Map is open no longer restores the previous project's section on close; the Navisworks Live Link index skips geometry-only leaves (no identifiers, most of a large model's nodes) so the first selection does not freeze Navisworks, and both Live Links rebuild their index at most every 20 s.
- **Navisworks Live Link: select + zoom work for IFC / NWC models** - the index only held geometry nodes, but the GUID is on the element node above them, so a selection from ManageBIM was never found. Covered by the new `ManageBIMSyncCheck` plugin in `tools	est-addins.ps1` (Live Link PASS on Navisworks 2025).
- **Revit Live Link**: a selection from ManageBIM / Navisworks is framed in the active view only (`UIView.ZoomAndCenterRectangle`) - `ShowElements` could open Revit's "searching through closed views" dialog; the Live Link button shows its state ("Live Link ● ON") instead of a dialog per click; errors are logged to `addin.log` instead of being swallowed; `SelectionSync.Apply` is public so it can be tested inside Revit.
- **AutoCAD / Plant 3D ribbon icons**: one icon per command (send, export, levels, attach / reload / detach reference), the same style as Navisworks, embedded in the DLL (no extra files to install).
- **Project clearances for the clash advice**: Clash Map › Project clearances (between services, sleeve gap, opening gap, free above trays), saved with the project; damaged values fall back to the defaults. Test `project_clearances_change_the_numbers`.

## 0.30.15 - 2026-12-01
- **Navisworks: its own ManageBIM ribbon tab** - Send | Coordinate (Issues, Coordination, Levels, Walk path) | Live Link (on/off + Zoom to selection) | ManageBIM, each with its own icon (white Phosphor glyph on the ManageBIM tile, `cargo run --example command_icons`). The buttons left Tool add-ins. The ribbon files (`en-US\ManageBIM.xaml` + icons) are installed next to the DLL for every Navisworks year. Verified in Navisworks Manage 2025.
- **Navisworks Live Link zooms to the selection**: a selection coming from ManageBIM / Revit is now framed in the view (30 % margin), not only selected; "Zoom to selection" turns it off.
- **Clash Map: automatic section box** - opening the map makes a section box over the storey of the selected clash (whole floor plan, from the level up to a top plane 15 cm above the clash); the **Top plane** slider moves the box top = the plan cut, so the 3D view and the sheet agree. Selecting a clash on another storey (click, N, level filter) moves the box; closing the map restores your own section. Levels closer than 1.5 m (e.g. "L2 TOS" under "L2") do not split a storey.
- **Technical clash recommendations** (`clash_advice`): reroute / penetration advice sized from the two elements and their properties - duct under a beam (drop + 45° offset run, or a flattened duct of the same area ≤ 4:1), drainage that can only fall, cable tray access space, water never above electrical, columns never cut; wall / slab penetrations with standard sleeve or opening sizes, sleeve length = wall / slab thickness, fire stopping by rating (damper / collar / pillows), structural approval and punching-shear distance for load-bearing walls and concrete slabs; wall vs slab and structural joints recognised as model coordination. Shown in the Clash Map and in the Dashboard report. Six unit tests.
- **Clash coordinates**: X / Y / Z in project coordinates (with copy button), grid and level in the Clash Map details; "Coordinates" on every clash sheet of the PDF / Word report.
- **Night light**: a Night light slider (0.1-5×) next to Night - moonlight and sky light at night, the same in the 3D view, Ray Trace and final renders (CPU and GPU); saved with the project.
- **Release tests**: `tools\test-dashboard.ps1` (every report image must show the clash) and `tools\test-render.ps1` (4K render with materials) run in `verify-release.ps1`.
- **Dashboard layout**: the indicator cards drew their label, value and detail on top of each other (a grid cell lays out horizontally) and were sized from the first cell only; they are now stacked, sized from the full row (3-9 per row) and readable at any width. The suggestions list shows the three most frequent different fixes with their clash count, and the priority table shows the full element names.
- **README**: new header and navigation, current screenshots (main window, Clash Map, Dashboard), the design guidelines moved to `docs/DESIGN.md`.
- **Fixes**: the Navisworks build compiled an explicit file list - a new source file was silently left out; it now includes the ribbon.

## 0.30.14 - 2026-12-01
- **Revit add-in: cleaner ribbon** - four large controls instead of eight: **Send to ManageBIM ▾** (send / send selection / export BIMC), **Coordinate ▾** (issues / coordination objects / reference model), **Live Link** and **ManageBIM** (all commands). Button ids are unchanged.
- **AutoCAD / Plant 3D add-in: one panel** - two split buttons instead of five large buttons in two panels: **Send to ManageBIM ▾** (send / export BIMC / import levels - `MBLEVELS` now has a ribbon entry) and **Reference ▾** (attach / reload / detach).
- **Dashboard: more detail** - new indicators **Project health** (0-100: clash resolution 50 %, model checks 25 %, closed issues 25 %; parts without data are left out), **Clashes resolved %** and **Critical open**, coloured green / amber / red. New **Priority clashes** table (open, Critical first, then the deepest penetration; click a row to zoom to the clash) and **Open by responsible / location / models** breakdowns. The PDF and Word reports carry the same tables. Covered by `health_score_weights_clashes_checks_and_issues` and `priority_and_breakdowns_use_open_results_only`.
- **Clash Map: drawing-sheet furniture** - graphic scale bar that follows the zoom, project-north arrow, a hover card on every clash marker (number, status, severity, depth, both elements, level), and vector icons instead of emoji in the toolbar.
- **Dashboard report images always show the clash**: each capture now dims the other elements, zooms to a close-up of the clash zone (±0.75-2 m) without the fly animation, and puts a section box around it so no wall or slab stands in front - whatever the user's clash settings (Others = Normal, auto-zoom off, a saved viewpoint). The settings and the section are restored afterwards. Verified on the sample models: 25 of 25 images show both elements with the target on the clash point (`MANAGEBIM_TEST_WINDOW=dashboard-export`).
- **Renders above 2K**: the progress preview no longer tone maps and re-uploads the full image every frame on the UI thread (4K: 311 ms per frame before, ~10 ms now, at most 4x per second, shown at ≤ 2048 px; the PNG keeps the full resolution). GPU renders read back only the colour sums for the preview (albedo + normal only at the end, for the denoiser), and the preview no longer darkens between read-backs (it divided older sums by a newer sample count). Measured with materials, 64 samples, GPU: 1080p 5.1 s, 1440p 7.3 s, 4K 18.3 s, 4096×2304 23.3 s (`MANAGEBIM_TEST_WINDOW=render`).
- **Installer**: the sidebar shows the current ManageBIM icon instead of the old three squares, and "What's new" is generated from this version's CHANGELOG section at build time (it still showed 0.30.9).
- **Revit add-in icons**: the ribbon buttons had no icon after an install (the installer puts the PNGs next to the DLL, the add-in looked in `Resources\`); fixed, and the icons are the current ManageBIM icon (`cargo run --example icon_png`).
- **Release checks**: `tools\backcheck.ps1` could never fail (a PowerShell scope bug discarded every failure); fixed, and it now also checks that both `Cargo.lock` files carry the current version (they lagged one release behind since 0.30.10).

## 0.30.13 - 2026-11-30
- **Clash Map**: last-resort fallback to a full top plan (ignoring the section box), so the 2D lines always show with the clash spheres.

## 0.30.12 - 2026-11-30
- **Clash Map never empty**: falls back to a full top plan when the cut misses the section box.

## 0.30.11 - 2026-11-30
- **Clash Map: slider pentru înălțimea planului de top** în toolbar-ul ferestrei (0.01..înălțimea cubului), regenerează desenul și păstrează clash-urile din interiorul cubului.

## 0.30.10 - 2026-11-30
- **Navisworks: removed the Live MCP bridge** (AgentPlugin + AgentEventWatcher + tools/navis_mcp_server.py) and its entry in the ManageBIM hub menu. Live Link selection sync (SyncPlugin) is unchanged.
- **Clash Map**: top-plan sheet keeps all clashes marked inside the section-box cube; adjusting the top plan height keeps the in-cube clashes visible.

## 0.30.9 - 2026-11-30
- **Navisworks Live Link + Live MCP bridge (the equivalent of pyRevit in Revit)**: the add-in now also starts a local bridge automatically on 127.0.0.1:8765 (override `MANAGEBIM_NAVIS_PORT`). It answers read-only queries — `/status`, `/selection`, `/elements?filter=&limit=`, `/help` — and safe commands — `/command {"name":"sync"|"select"|"export"}` — on the Navisworks UI thread. `tools/navis_mcp_server.py` exposes these as MCP tools (`navis_status`, `navis_selection`, `navis_elements`, `navis_command`, `navis_live_link`); register it in `opencode.json` under `mcp.navisworks`. Live Link selection sync (existing `SyncPlugin`, `%LOCALAPPDATA%\ManageBIM\Sync\navis.sel`) can be toggled with `navis_live_link`. Verified live on `Architecture.nwc` (status, find "Curtain Wall Dbl Glass", select 12 panels, sync on).
- **Clash Map verified to clip everything to the section-box cube**: numeric check (0 endpoints outside, incl. a tight 6 m box and a wide box) + rendered SVG inspection + `clash_map_uses_a_top_plan_without_changing_the_2d_view` / `clash_map_drawing_stays_inside_the_section_box`.
- **Navisworks: glass / curtain-wall panels no longer disappear**: Navisworks reports Revit glazing as 100% transparent, so the export wrote alpha 0 and the 3D shader discarded it (`a < 0.01`). The exporter now keeps at least 15% opacity, like the Revit and AutoCAD exporters. Verified headless on `Architecture.nwc`: 5,454 elements / 1,046,384 triangles, 2,711 curtain panels + 27 windows with alpha **38** instead of **0**.
- **Clash Map always uses a real TOP plan**: the map is cut at `section_cut_offset` above the section-box floor (not at the box's top face) and no longer temporarily changes `Settings › 2D view`, so the 2D Drawing Preview keeps its direction and position. If the saved offset is tiny (e.g. 0.05 m) and the box starts below the model, it falls back to a real plan height instead of an empty sheet. New `App::clash_map_drawing()`; PDF / DWG export uses the same drawing. Covered by `clash_map_uses_a_top_plan_without_changing_the_2d_view` and the PDF / DWG export test with a 0.05 m offset.
- **Clash Map: everything inside the cube**: the 2D sheet is clipped to the section-box rectangle (walls, visible / hidden edges, grids, dimensions and labels), and the map bounds / zoom and the suggestion overlay use only the clashes that pass the current filters and lie inside the box. Covered by `clash_map_drawing_stays_inside_the_section_box`.
- **GPU texture budget (roadmap: 8K layer decision)**: Settings › Appearance now offers Auto / 512 MB / 1 GB / 2 GB / 4 GB. The number of texture-array layers is computed from the budget, so a large GPU can load several 8K PBR materials instead of one. Covered by `texture_budget_raises_the_layer_count_on_a_large_gpu`.
- **`bimc_info` diagnostics**: optional filter argument (name / category / level / GUID / property text) plus a category summary and alpha range, so "missing glass" exports can be checked without the GUI.
- **Navisworks headless path verified**: `nwd2bimc.exe --year 2025 Architecture.nwc` completed with exit 0 (5,454 elements / 1,046,384 triangles / 102,363 properties / 0 warnings) — the earlier `CO_E_SERVER_EXEC_FAILURE` did not reproduce. This closes the last unverified add-in path in the roadmap.
- **Roadmap / backlog corrected**: C2 (progressive IFC import) was already implemented (background loading with progress bar and Cancel); it is marked as shipped.
- **Verified in 0.30.9**: `cargo check --all-targets` and `cargo test -j 1` pass (all lib + integration tests, 0 failures); Navisworks headless export verified with real `Architecture.nwc`; installer rebuilt with the updated Navisworks DLL and installed silently (exit 0, Revit + AutoCAD + Navisworks add-ins installed, registry 0.30.8).

## 0.30.7 - 2026-11-30
- **Installer: no more false "installation failed"**: `install.ps1` now forces exit code 0 after a completed install, so a non-zero exit from an add-in installer (host application open) cannot mark a successful install as failed. Verified with a silent install while Revit / Navisworks / Plant 3D were open.
- **Installer tuning for 0.30.7**: the wizard window now uses the real ManageBIM icon (`tools/icon_gen.rs`, same as the app and the README) instead of the old procedural boxes, and the Welcome page has a "What's new in 0.30.7" card. Upgrades now report how many old files were deleted when the previous application folder is wiped.
- **Clash Map legend + count on the sheet**: bottom-right card with the visible clash total and a coloured row per status (New / Active / Reviewed / Approved / Resolved). The caption now shows visible/total clashes.
- **Clash Map level filter and navigation**: a level ComboBox in the map toolbar, plus "⏭ Next" (key **N**) which selects the next clash that still needs attention (not Approved / Resolved) and focuses the 3D view. A pure helper `next_unresolved` is unit-tested.
- **Clash provenance / annotations**: a `clash_provenance()` helper resolves test, rule, both models, element names, GUIDs, levels, grid/location, coordinates and the found timestamp. It is shown in the Clash Map details ("Source / provenance"), on hover in the results table, in the Item 1/2 panel and as a label on the single-clash marker in the 3D view.
- **Clash Map PDF / DWG export**: 📄 / 📐 buttons export the exact TOP sheet with coloured clash circles, numbers, a legend and the title block (PDF) or 1:1 model-space layers `CLASH_<status>` (DWG/DXF). Status colours are shared by the PDF writer and the DXF layer table.
- **PBR secondary maps at half resolution**: `load_texture_at(path, n)` + `pack_pbr_at(...)` load normal / roughness / metallic / AO at half the albedo size and sample them while packing; at 8 K that is 64 MB instead of 256 MB per map. Albedo and all GPU layers stay full-size. The tier-changing tests are serialised to avoid a global-state race.
- **Plant 3D "all properties" mode (opt-in)**: `MB_PLANT_ALL_PROPS=1` keeps every column of every table in the class chain — internal / hidden / `?` / BLOB values included, with original names and full numeric precision — in addition to the curated set. `find_project_dbs()` discovers all `.dcf` files. The default reader is unchanged.
- **`examples/bimc_info.rs`**: prints element / triangle / property counts, GUID and level coverage and a property sample from any `.bimc`, for verifying host exports without the GUI.
- **Verified on this machine**: Revit 2025 add-in loaded via MCP; Navisworks ribbon "Send to ManageBIM" exported `Architecture.nwc` → 5,454 elements / 1,046,384 triangles / 102,363 properties / 0 warnings; Plant 3D sample `2-P-001.dwg` → 1,785 elements / 360,716 triangles / 173,311 properties with Plant 3D class, PnPID and GUID; damaged-file robustness (6,559 variants) and 40-reload endurance both pass; `cargo check --all-targets` clean (apart from the existing OCCT notice).

## 0.30.6 - 2026-11-29 (docs and tools)
- **`tools\set-recommended-settings.ps1`** (new): applies the recommended settings on a machine after installing (texture size 2K by default), with a backup of the previous file. The settings are per machine and not in git, so this is the way to get the same behaviour on another computer.
- **README: "Working from another computer"** — clone / pull and build, or install from Releases, plus the table of what is per machine (settings, texture size, project paths, MCP token) and how to carry it over.

## 0.30.6 - 2026-11-29 (Clash Map rebuild)
- **Clash Map rebuilt on the real 2D drawing**: the window now shows the actual TOP view produced by the same code as the DWG / PDF export and the "2D Drawing Preview" — Inventor style, thick cut outline, visible edges, dashed hidden lines, hatch, dimensions and annotations — on a cream sheet that fills the whole window (zoom with the wheel, pan with drag, double-click = fit). The 2D Drawing Preview window itself is untouched.
- **Clash markers where the clash is**: every clash of the current test is drawn on the sheet at its real position, as a small sphere coloured by status (with a highlight and a dark outline so it reads on paper); the selected one gets a yellow ring and a number, numbers appear when zoomed in. Clashes respect the same status filter as the results list and, with a section box on, only those inside the box.
- **Suggestion on the sheet**: the arrow to the nearest collision-free position and the alternative MEP route with the penetration rectangle are drawn in the same coordinates as the drawing.
- **Window sizing**: the sheet and the details column take exactly the space the window has (like the 2D preview), so there is no empty area and the window can be dragged smaller / larger in any direction.
- **Right column**: name, elements A / B, "How to fix" suggestion, status, editable comment, 🎯 Focus + Section box and the 2D close-up preview.
- **Clash Map vertical resize unblocked**: the saved window height now subtracts only the real chrome (76 px) instead of 120 px, and the minimum height dropped to 180 px — the window can be dragged shorter/taller without the content forcing a minimum size. The 2D section drawing in the zoom preview is unchanged.
- **8K texture error logged once**: a PBR material rejected by the layer limit is marked as failed per signature, so the `Too many textured materials for 8192 px` message no longer repeats on every UI frame. The hint now says to *lower* the texture size (lower resolution gives more layers).
- **Texture upload without the huge staging buffer**: the GPU array is allocated once per size and filled layer by layer with `texSubImage3D` instead of copying every layer into one ~1 GB buffer in RAM (visible at 8K, where a layer is 256 MB).
- **8K warning in Settings**: choosing 8K now shows that it costs about 1 GB of graphics memory for a single material and freezes the view while the maps load; 4K is recommended for normal use.
- **`tools\test-project-check.ps1`** (new): opens a real project through MCP on a separate instance with a temporary profile, measures how long the models and the materials take and reports the texture errors — used to confirm the 8K cost on this machine.
- **Clash Map — 2D section drawing**: with a section box active, the map draws the footprints of all elements inside the cube and shows only the clashes inside it (X/Y/Z). The preview in the details panel is now a real 2D top drawing with visible (solid) and hidden (dashed) edges from the same hidden-line removal used by the "2D view" of the section box, and it projects every clash inside the cube as a sphere marker. The window keeps its vertical resize (content sized from the saved window size; details scroll independently).
- **README**: redesigned in the style of the UI brief (design direction, principles, preserved layout, visual rules, zone styling, interactive states, acceptance criteria), in English, with screenshots and the new application icon exported from `tools/icon_gen.rs` (`docs/images/managebim-icon.png`).
- **Clash Map window stability**: it no longer moves or grows by itself — egui remembers the size/position and the content never asks for more room than the window has. Resizing is done only by dragging the window edge; the two-column layout adapts to narrow widths.
- **Levels on / off** in the horizontal toolbar (and the Clash Map toolbar), showing / hiding level lines; grids + levels defined in the model are visible by default.
- **Add panel** menu: **Restore all panels** (undo F11 / autohide / closed panels) and **Add all panels** to the status bar; no panel is lost.
- **8K PBR textures**: Settings › Appearance › Texture size now has 512 / 1K / 2K / 4K / 8K. Native 8192 px images are kept when the GPU supports them and downgraded gracefully otherwise; the layer budget is adjusted so GPU memory stays sane (one 8K textured material). Texture settings now actually apply when clicked.

## 0.30.0 - 2026-11-29 (stability release)
- **Path Trace timer fix**: the GPU job could finish with 0 samples (driver error / cancel) and leave the progress label counting up for ever ("Preparing scene · 36 s" with Start still enabled). The elapsed time is now frozen as soon as the job is done and the label says the render ended before the first sample. The window title no longer claims "progressive CPU" — rendering can run on the GPU.
- **2D Clash Map** (new button in the Coordination ribbon tab): a separate, resizable window with all clashes of the current test as dots coloured by status, numbered labels when zoomed in, scroll to zoom (clamped) and drag to pan. Clicking a dot focuses the 3D camera on the clash — the same `FocusClash` action used by the results table.
- **Move suggestions, purely informative**: for the selected clash the map draws an arrow from the element to the nearest collision-free position (distance + clearance), checked against all nearby elements so it never suggests moving into a third obstacle. The right-hand panel explains "How to fix" in plain language (MEP first: pipes / ducts / cable trays are easier to reroute than walls and slabs), lets the user change the clash status and edit / save the comment, and has a "Focus + Section box" button that flies the camera to the clash and wraps the two elements in a section box. Nothing in the model is moved. A smooth alternative route with a wall-penetration rectangle is drawn for MEP clashes.
- **Safety margin** for the suggestion is configurable in Settings (Clash UI), default 0.3 m.
- **MCP connection**: one-click Start / Stop server button in the AI connection window header, next to the live status.
- **Verification hardening**: `tools\backcheck.ps1` runs before the build/installer (version consistency, scripts wired, CHANGELOG, clippy baseline); `verify-release.ps1` now also runs the headless `--check` CLI (JSON report + version assertion) and `tools\test-ui.ps1` (screenshot smoke for the welcome dialog and Settings search).

## 0.29.7 - 2026-11-29 (local build)
- Clash "move suggestion" overlay: opt-in (`show_move_hint`, off by default), arrow + ghost of Item 1 at the nearest collision-free position with distance and clearance, vertical fallback (over / under) when no horizontal spot is free.

## 0.29.6 - 2026-11-29 (polish release)
UI/UX polish from the roadmap — the application is functionally complete, these make it easier to discover and use:
- **Welcome dialog on first run**: a one-time dialog with the essential shortcuts (Ctrl+K palette, Ctrl+O / Ctrl+S, Ctrl+Z / Y, F1, F5 / Ctrl+F5, Ctrl+F, Alt+1..4, Home / Ctrl+0), with "Got it" and "Open Settings" buttons. `first_run` is saved in settings.json.
- **Search in Settings**: a search box filters the sections (Appearance, Selection, Sections & export, Navigation, Keyboard shortcuts, Profile, Workspaces, Scripts, Files) by keyword; the query lives in app state, not in the saved file.
- **Recently closed panels**: the last 5 closed panels are remembered in the layout and offered at the top of the View › Windows › Panels menu.
- **Alt+1..4 focus panels**: Alt+1 / 2 / 3 focuses the Left / Right / Bottom dock area (raises it and un-hides it), Alt+4 opens Properties.
- **High Contrast theme** (WCAG AA): pure black / white with a yellow accent and cyan selection; strong outlines kept (skips the "borderless" softening pass); available in View › Theme, Settings › Appearance and the command palette.
- **Workspace presets**: 4 slots in Settings that save / restore the whole panel arrangement (dock positions, open panels, active tabs, autohide).
- **Colour-blind safe clash colours**: blue / orange (Okabe–Ito) instead of red / green for clash elements A / B, with text labels always shown alongside colours.
- **Contextual F1 help**: F1 opens the manual on the page matching the active ribbon tab (was: only the keyboard-shortcuts window).
- **Annotation scale**: measurement labels, tags and grid bubbles in the 3D view can be scaled (0.7×–2×) independently of the interface font.
- **Test hook**: `MANAGEBIM_TEST_OPEN_SETTINGS` opens the Settings window at startup (used by the screenshot smoke tests), alongside the existing `MANAGEBIM_SCREENSHOT`.

## 0.29.5 - 2026-11-28 (published)
- **Headless model checks**: `ManageBIM --check <model> [more models] [--ids spec.ids] [--out report.json]` runs the quality checks and the IDS rules without opening a window. The JSON report has the models, the quick checks, the rules and every failing element (name, type, level, GUID, reason); exit code 0 = pass, 1 = failures, 2 = usage / load / IDS error. On Windows it attaches to the console that started it.
- **5D cost** (`src/cost.rs`, Quantities › 5D cost): a price catalog read from Excel / CSV (`Code`, `Description`, `Unit`, `Unit price`, optional `Budget`; decimal comma and thousands separators accepted) is matched to the quantified groups by code or description. Each group gets quantity × unit price, budget and variance (budget − amount); totals, matched / unmatched counts and the catalog are saved in the project. Export to Excel (`Cost` sheet with SUM totals) or CSV through the UI, the CLI-independent MCP tools or the file menu.
- **MCP test tooling**: `get_performance`, `set_performance`, `run_check`, `get_log`, `load_price_catalog`, `get_cost`, `export_cost`. Together with `get_render_status`, `capture_view` and `test-raytrace.ps1` this covers performance, checks, logs and cost without a human watching the screen.
- **Performance counters (C1)**: `DrawStats` records what `draw_lists()` actually draws after frustum / section / LOD culling - elements and triangles total vs. drawn, hidden, culled by each reason, merged ranges (draw calls), point-cloud points. `get_performance` exposes it and `set_performance` can turn simplification off / set the pixel threshold and cloud density for A/B measurements.
- **Notifications and exit**: toast messages wrap onto several lines (the `+N` counter moved below the text) and the window close asks for confirmation: Save and close (when a project is open), Close without saving or Cancel / Escape. Programmatic closes (restart for graphics, screenshot mode) bypass the question.
- **Stability / CI**: clippy baseline 33 → 0 with `as_chunks` (minimum Rust 1.88); `quality.sh` detects a finished clippy run by its `Finished` line so a zero-warning baseline is valid; `available_memory()` is Linux-only, so the memory estimation test passes on FreeBSD.
- **Top bar**: removed the redundant **Light** button (the same controls are in the View › Lighting panel), made the **ManageBIM** title larger, moved it to the left edge and added the application version next to it.

## 0.29.2 - 2026-11-28 (published)
- **Interactive Ray Trace in 3D**: the band drawn for the sample in progress used to be divided by the number of *finished* samples, so it appeared as a bright stripe / blotch that never settled on a slower graphics card. The display pass now uses a separate divisor for those rows, restores the OpenGL scissor box after each band, and restarts the accumulation when the hidden elements, lamp kind, sample count or denoise setting change. The normal view is kept only until the first whole sample exists, so no black rectangle rises over the 3D view while the image starts to accumulate (the overlay says "preparing the image"); after that the path-traced image stays on screen continuously while later samples are drawn in bands. The half-resolution preview while the camera moves was removed: it recreated the accumulation targets and cleared them every time `moving` toggled, which made the view flicker between half and full size and restart from 0 samples.
- **Damaged files can no longer abort the process**: a 20-byte Radiance `.hdr` header could ask for 12.8 GB before any pixel was read, and its RLE decoder could panic above the old fixed 8192-pixel row buffer; LAZ headers could ask for about 10 GB from a 100 MB file. Sizes are now checked against the payload and a hard ceiling, and the HDR decoder has a row buffer sized from the header.
- **OpenGL resource handling**: incomplete float render targets are no longer cached as valid; failed SSAO / shader allocations free the textures, framebuffers and programs they already created instead of leaking VRAM after a driver or resize failure.
- **Release scripts**: `tools\build-release.ps1` now passes `--features addins` (without it cargo refused to build the add-in installers) and includes the Navisworks installer.
- **Verification**: new MCP tools `get_render_status` and `capture_view(live: true)` (the accumulated 3D view, not a new render), plus `tools\test-raytrace.ps1` (Ray Trace smoke test), `tools\verify-release.ps1` (tests → clippy → build → setup → smoke → SHA256), `fuzz\` targets for HDR / BIMC / LAS and a CI guard against "0 tests ran".
- **Functional fixes found by audit**: "Place in 3D" computes a real face normal (the light no longer lands at a triangle vertex); the OSNAP *Surface* checkbox is respected; viewpoint **Update** stores the visual style, cut plane, dimensions and look; **Go to** restores the saved selection; report exports no longer silently change the look; cable trays / Romanian pipes are no longer classified as HVAC ducts; IFC angle properties are exported in radians (IFC's unit) instead of degrees; AutoCAD install reports success only if both the XML and a DLL were written; MCP `run_script` no longer executes the Rhai code twice; a failed GPU path-traced capture now returns a clear error instead of silently showing the raster view.

## 0.29.1 - 2026-11-27
- **Light bounces between surfaces** (renders and the Ray Trace view, CPU and GPU): the sun and lamp light now bounces up to 4 times (2 by default) instead of once - it goes on from wall to wall, so rooms lit through a window or by lamps are brighter and more even, and corners are no longer dark. **Light bounces** slider in the Path Trace window (1 - 4; each bounce adds less light and costs one more ray per sample).
- **Ray Trace view refines faster on fast graphics cards**: up to 64 samples per frame within the frame's time budget (it stopped at 8, leaving fast cards idle most of each frame); slow cards are unchanged.
- **Fewer ways to close ManageBIM**: running out of graphics memory while loading a model skips that model instead of closing the app; quantity take-offs, the 4D simulation buttons, the viewpoint report and the off-screen capture no longer stop the app if their data is missing; fewer `unwrap` in the code (47 -> 24; half of the rest are conversions of slices whose length is checked first).
- **Damaged LAS point clouds can no longer close ManageBIM**: a header declaring point records too short for their format made the reader go past the end of the file; found by the robustness test run with 16x more damaged variants (6,559 damaged files of every format, none crash now).
- **AI connection (MCP): new `render_settings` tool** - an assistant can turn the Ray Trace view on / off and set the light bounces, brightness and sun, then look at the result with `capture_view`.
- **Same line endings on every computer**: a new `.gitattributes` keeps the files with LF in the repository and checks them out with the computer's own line endings, whatever git is set to - working on two computers no longer shows every file as changed.
- **Code care**: clippy warnings 130 -> 33 - the rest are `chunks_exact` -> `as_chunks` suggestions new in Rust 1.88, kept for older compilers (complex types got short names, e.g. `CadSegs` for the 2D drawing lines; loops and clamps written plainly; DXF layer colours in one `match`); the 3D view function `viewport()` split from 1,770 to about 700 lines (overlays, coordination-object gizmo, light drawing and clicks in their own functions); the 4D simulation, point cloud, update check, bSDD search, viewpoint folders and section options grouped in their own state structs.

## 0.29.0 - 2026-11-27
The stable release of the 0.29 release candidates (rc1 - rc3, below), plus:
- **Ray Trace stops at once**: switching the Ray Trace view off (or closing the Path Trace window during a render) stops the rendering immediately. Each sample is drawn in short bands with a time budget per frame, so even a big model never blocks the interface (and never hits the Windows graphics timeout); fast graphics cards get several samples per frame.
- **Start page in the colours of the theme**: its own background and the theme's text colours (with a white or sky 3D background the names and dates were unreadable), vector icons on the welcome cards, the tagline no longer overflows, and the ribbon above it stays readable in the Light theme.
- **Nothing else to install on Windows**: the programs carry the C runtime themselves and the Visual C++ runtime the denoiser needs is installed next to ManageBIM (a clean Windows used to need the Visual C++ Redistributable - even the setup wizard did).
- **Works without a capable graphics card**: when the graphics card / driver has no OpenGL 3.3 (virtual machines, old Remote Desktop, very old drivers), ManageBIM starts with Mesa's software OpenGL (llvmpipe) by itself; the 3D view also offers *Restart with software rendering*, and Settings › Graphics has the switch. "Software GL" in the status bar says when it is in use.
- **Release candidates update to the stable version**: the update check now knows that 0.29.0 is newer than 0.29.0-rc3; the GitHub release cleanup keeps the last three stable versions and removes the release candidates (it would have removed the stable release itself).
- The official installer now includes the render denoiser (Intel Open Image Denoise) and Mesa (they were only in locally built installers).
- **Clean upgrades**: installing over an older version removes the old application files first, also when the previous version was installed in another folder; the Revit, AutoCAD and Navisworks add-ins replace their whole folder (no file of an older add-in stays), and add-ins not chosen this time are removed instead of staying at the old version. A folder typed by hand that already holds other files is never emptied (ManageBIM goes into a ManageBIM subfolder). Settings > Apps and the setup wizard show the real installed version (they always said 0.28.1). Your settings and local data are kept.
- Settings files with a byte-order mark (saved by some editors) are read correctly instead of being ignored.

**From 0.28.9 to 0.29.0 in short**: GPU path tracing and the interactive Ray Trace view (progressive, denoised, indirect light); every length unit incl. ft-in; OSNAP up to 40 px with a visible capture zone; Light and Ray Trace buttons on the navigation bar, brightness up to 6; IFC Mapping in its own window and Settings with application preferences only; add-in errors shown in ManageBIM; add-ins guarded and tested automatically (AutoCAD, Navisworks, Revit self-test); damaged IFC, DXF, OBJ, PLY, FBX, STL, .bimc, LAS, E57 and glTF files never close the app; English code comments.

## 0.29.0-rc3 - 2026-11-27 (release candidate)
- **Ray Trace view is clean sooner**: while the camera moves and in the first samples, a quick edge-aware filter (guided by each surface's colour and orientation) removes most of the grain; edges and textures stay sharp, and the filter fades out as samples add up (the converged image is not blurred).
- **Indirect light** (CPU and GPU renders): sunlight now bounces once off the surfaces it hits - a sunny floor lights the ceiling above it, walls tint each other - so interiors and spaces under slabs are no longer flat and dark.
- **Damaged point clouds can no longer close ManageBIM**: a damaged E57 or LAZ header made the reader ask for terabytes of memory (which ends the application, not just the reading), and damaged E57 text could stop it too; both now give a clear error. The robustness test now also builds and damages E57 files (3,359 damaged files, none crash).
- **Revit add-in self-test**: `tools\test-addins.ps1` now also tests Revit - it starts Revit with a sample model, the add-in exports the 3D view like *Send to ManageBIM* and closes Revit (only when started by the test). If Revit is waiting for you to allow the unsigned add-in ("Always Load"), the test says so.
- Code care: `ClashState`, `MaterialsState` and `McpState` group the app state; the navigation bar and the view cube have their own files; the code comments are in English.

## 0.29.0-rc2 - 2026-11-27 (release candidate)
- **Ray Trace view fixed**: only one rectangle of the view was refreshed (the part matching the 3D view's place in the window), the rest kept adding old frames and turned pale with ghosts of earlier views. Every pixel is now refreshed; the same fix applies to GPU renders and path-traced captures.
- **Path Trace renders only in its window**: while a final render runs, the 3D view goes back to normal (the live Ray Trace view pauses and resumes afterwards); an AI capture with `ray_trace` no longer leaves Ray Trace turned on.
- **No more dark blotches in renders** (CPU and GPU): the sky occlusion now fades smoothly with the distance of what is above (it was all or nothing within 2.5 m, which made patches on floors under beams and slabs), and the sun disc is closer to the real one (shadows were blurred into soft stains).
- **Light and Ray Trace on the navigation bar** at the bottom of the 3D view (💡 opens brightness, ambient, sun and shadows right there).
- **The chosen length unit is used everywhere**: an old setting reset it to m / mm on every frame, so ft-in, ft, in and cm did not show in measurements.
- **IFC Mapping window** no longer grows taller by itself.
- **Damaged files**: E57 and glTF readers no longer stop the app on a damaged file (a crash inside the glTF library is caught); the robustness test now also covers LAS and glTF (about 2,600 damaged files, none crash).
- **Large point clouds fit in memory**: E57 / LAS / LAZ keep one point in N when the free memory is low (not only above 40 million points), with a note saying so.
- **Endurance test**: 40 reloads of a model must not grow memory or the caches.
- **Add-in test: 8 checks** - AutoCAD BIMCSEND, MBLEVELS and **MBREFERENCE**; Navisworks export, Levels, Walk path and **Issues** (new "quiet" / "file=" mode of the Issues plugin for Automation).

## 0.29.0-rc1 - 2026-11-26 (release candidate)
- **Path tracing on the graphics card**: Render › Path Trace now renders on the GPU - many times faster than on the processor, with the same light model (soft sun shadows, sky / HDRI light with ambient occlusion, lamps with one bounce, GGX reflections, clearcoat, sheen, glass, PBR textures, section planes) and the same Intel Open Image Denoise at the end. The processor is still used when the graphics card cannot do it, or when *Render on the graphics card* is turned off in the Path Trace window.
- **Interactive Ray Trace view** (Render › Ray Trace), like Interactive Ray Trace in Navisworks: the 3D view itself is path traced and refines while the camera stands still (half resolution while it moves), up to the number of samples set in the Path Trace window (256 by default), then it is denoised. Changing materials, colours, hidden items, the section or the lamps updates it automatically. While it is on, Render › Image, the Dashboard pictures and the AI `capture_view` (new `ray_trace` option) are path traced too.
- **Light button in the top bar** (💡 Light): brightness, ambient light, sun intensity and shadows one click away, with Default and *More lighting…*. **Brightness goes up to 6** (it was 2.5) in all places.
- **All length units for measurements**: m, cm, mm, ft-in (feet and inches with 1/16" fractions, e.g. 10' 4 1/2"), ft and in - in the status bar, Settings and View › Options (which offered only millimetres). Areas are in m² or ft². The walk path lengths and *Moved by* also follow the unit.
- **OSNAP up to 40 px** (was 24), the snap marker (vertex square, midpoint triangle, edge cross) grows with it and the capture zone is drawn around the cursor while measuring, like the AutoCAD aperture; Settings shows a preview of the size.
- **IFC Mapping has its own window** (BIM › Map classes): the class / type rules with a filter, MVD, CSV import / export and Default. **Settings now holds only application preferences**: the cut options (view, hatch, dimensions, levels, title block) are in the Annotation tab, which also gets an **Annotate** switch.
- **Add-in errors are shown in ManageBIM**: an error of the Revit, AutoCAD / Plant 3D or Navisworks add-in appears as a notification here too (from addin.log), not only in the host program.
- **Add-in test covers Navisworks Levels and Walk path**: `tools\test-addins.ps1` now runs ManageBIM Levels (selection sets and plan viewpoints) and Walk path (viewpoint animation) through the Navisworks Automation API, besides the export and the AutoCAD commands (6 checks, all passing here).

## 0.28.9 - 2026-11-26
- **Level preview you can navigate**: in the Level & Storey Manager the ortho elevation now **zooms with the mouse wheel** (around the cursor), **pans** by dragging an empty area (or with the middle / right button) and fits again on double-click. **Model levels can be dragged too**: the first drag copies them to your levels (Use my levels turns on) so they can be moved.
- **Tidier ribbon**: every command is on one tab only. Dashboard stays in Home (removed from Share); Find Items / Sets in Home and Select (removed from Coordination); Profiler in Display (removed from Analyze); Point Cloud in View; Lighting and Render Image in Render; the property editor in BIM; BCF with the issues in Review; Title Block in Annotation; Save View in Viewpoint. The Select tab keeps Select & Search, Select Similar and Live Link (Visibility and Display stay in Home). Buttons with the same name but a different job were renamed: *Levels in Cut* (Annotation), *New Template* (View), *Stop Sharing* (Review).
- **Add-ins never close Revit, AutoCAD / Plant 3D or Navisworks**: every ManageBIM command runs inside a guard - an unexpected error is written with all its details to `%LOCALAPPDATA%\ManageBIM\addin.log` and a short message is shown, instead of reaching the host program (Esc during a pick in Revit is still a normal cancel). The plan and issue windows log drawing errors instead of showing the .NET crash dialog.
- **Add-ins checked for every supported version**: they build against Revit 2023 - 2026, AutoCAD 2021 - 2024 and 2025+, Navisworks 2022 - 2026.
- **Automated add-in test** (`tools\test-addins.ps1`): in every AutoCAD / Plant 3D installed it runs BIMCSEND and MBLEVELS in the console version of AutoCAD (no window) and checks the .bimc, the level lines, UCS and XData; in every Navisworks installed it exports a sample IFC with the add-in; for Revit (no headless mode) it prints the manual checklist.
- Code care: `ui.rs` split into ribbon, viewport, start page and docking modules (6,500 -> 2,300 lines), `app.rs` into clash, search, measure and project types (3,400 -> 2,500 lines); the level state grouped in one place; clippy warnings 226 -> 130; English comments in the new code.

## 0.28.8 - 2026-11-26
- **Levels in Plant 3D / AutoCAD and Navisworks** (they have no real levels): View › Grids & Levels › **Send Levels** sends the project levels (from IFC, Revit, DWG or your own); then
  - **AutoCAD / Plant 3D - command MBLEVELS**: a level line and label at every elevation (layer MB-Levels), a **named UCS** per level ("Level - Level 1" - work straight on that level), and the **level on every object** by its bottom elevation (XData MANAGEBIM_LEVEL, shown as a property when the DWG is opened in ManageBIM). Running it again replaces the previous levels.
  - **Navisworks - ManageBIM › Levels**: one **selection set per level** (Sets › "ManageBIM levels": hide, filter, use as Selection A / B in Clash Detective) and one **plan viewpoint per level** (top view, section box between the level and the next).
- **Detailed Dashboard report** (PDF / Word): every clash test gets its own page - status and severity bars, the **groups** (count, open, status, assignee) and **every clash** (status, severity, distance, Item A / B, location by grid and level, assignee); then a **sheet for every open clash** with a picture of it (the clashing elements highlighted, the rest dimmed, a red ring at the clash point) and all its details (first clash of every group, up to 60 sheets).
- **Viewpoints & markups in the report**: a table of all viewpoints (status, priority, assignee, number of markups and comments) and **a sheet per viewpoint** with its picture - its camera, section and hidden items - **with the redlines drawn on it**, plus description and comments. The camera, section, hidden items and selection are put back afterwards.
- **Level & Storey Manager** (View › Grids & Levels › Edit Levels): the storey schedule from top to bottom - name, elevation from ±0.00, **storey height**, real Z, add a level **above / below**, delete - next to an **orthographic elevation of the model** (front or side) with the level lines, the **±0.00 line in red**, the storey heights and the elevation under the cursor; drag a line to move a level. ±0.00 can be set at the lowest level or at the bottom of the model. Levels only change labels and references (level lines, clash / issue locations, section by level, Dashboard, levels sent to Plant 3D / Navisworks), never the geometry.
- The **View tab no longer flickers** after a render (the ribbon kept switching between two widths).
- **Dashboard no longer crashes** when its window is narrow ("assertion failed: 0.0 <= width").
- **Stability**:
  - **Damaged files** do not crash the reader: a new test opens about 6,500 truncated or corrupted copies of IFC, DXF, OBJ, PLY, FBX, STL and .bimc files and checks every one ends in a clear error, not a crash.
  - **Files too big for the free memory**: a warning before loading (file size, the memory it needs, the memory that is free), with what to do.
  - **Old graphics drivers**: if the 3D window cannot be opened, a message explains that ManageBIM needs OpenGL 3.3 and what to do (update the driver, use the dedicated graphics card, enable 3D acceleration over Remote Desktop / VM) instead of closing without a word; the 3D view shows the OpenGL version found and the graphics card.

## 0.28.7 - 2026-11-26
- **Smart sets** (Sets › ✨ Smart set…): build a search set by picking a property and ticking its values, with the number of items for every value and a live total (values of one property = OR, different properties = AND); **suggestions from the selection** ("the selected items share System = Supply Air, Level = Level 2" - one click adds them); **type what you want** ("ducts level 2", "walls, EI60", "valves cs150") and the conditions are filled in for you to adjust. Save it, select it, or save it straight **into a clash test's exclusions** or as **Selection A / B**.
- **Sets in Clash Detective with one click**: every set has a ⛔ menu - exclude it from any clash test (tick / untick) or make it Selection A / B of the current test.
- Level labels move up at most two rows before one is hidden, so small models keep all their labels.
- **Dashboard** (Home › Project and Share › Report): one window with the project at a glance - models, open clashes, open issues, Model Checker errors, levels, 4D tasks as cards; every clash test with a status bar and Critical / Major / Minor counts; issues by status, priority and assignee; models, the biggest categories and the levels. **Export as a professional PDF (A4) or Word (.docx) report** with the same content.
- **"Ignore everything like this…"** (right-click a clash result): Smart set opens with Item A, B or both selected and their shared properties suggested; tick what to ignore and **Save & exclude** adds it to that test's exclusions in one step.
- **Search sets show what changed**: after the models are updated, a set that gained or lost items shows "+3 -1" in the Sets panel (hover: which items); click to accept.
- **Headroom / Egress buttons** add the test (or open it) at its settings instead of running it straight away: set the height / distance and grid step, then press Run Test. More can be added from Clash Detective › Templates.
- **Undo / Redo cover model changes too** (Ctrl+Z / Ctrl+Y): properties you wrote, colour overrides, materials and material rules come back together with the selection, visibility, section and camera of that moment.
- **Walk paths to Navisworks**: Viewpoint › Walk Path › **To Navisworks**, then in Navisworks ManageBIM › Walk path (also in the ManageBIM window): the path becomes a **viewpoint animation** in Saved Viewpoints - key frames at equal distances (constant walking speed), at eye height, looking ahead - ready to Play. If Navisworks refuses the animation, the frames land in a folder of viewpoints instead.
- **The model no longer stays transparent** after leaving Clash Detective (or TimeLiner) by lowering the bottom panel: the clash / 4D display is only on while the panel is visible.

## 0.28.6 - 2026-11-26
Fixes found by testing the add-ins in Revit 2025, AutoCAD Plant 3D 2025 and Navisworks Manage 2025.
- **Revit › Send selection** failed with "not a valid exportable view"; it now exports the 3D view and keeps only the selected elements.
- **AutoCAD / Plant 3D**: the installer adds the ManageBIM add-in folder to AutoCAD's trusted locations (every profile; removed on uninstall), so AutoCAD no longer asks "Always Load" for the unsigned add-in at every start.
- **Plant 3D levels**: objects on layer "0" get the project **area** (the drawing's folder in the Plant project, e.g. "Area_2") as level - from the add-in and when a Plant DWG is opened directly.
- **Duplicate properties** with the same value and a name written two ways ("Actuator Height" / "ActuatorHeight") are merged.
- **Level labels** stay at their level; on models with many levels the overlapping ones are hidden (the level lines stay, with a note) instead of piling up in a column.

## 0.28.5 - 2026-11-26
- **Headroom check** (Coordination › Space checks › Headroom): points on every floor slab; the first beam, duct, pipe, cable tray, air terminal or stair above that is lower than the minimum clear height (2.10 m, editable) becomes a result in Clash Detective - obstacle × slab, with how much is missing (Critical from 200 mm, Major from 50 mm). Walls, columns, door heads and furniture standing on the floor are ignored.
- **Egress check** (Space checks › Egress): per level, walking distance around walls to the nearest exit - exterior doors on the lowest level, stairs / ramps above - longer than the limit (45 m, editable), and floor areas or whole levels without any exit. Space (or slab) × nearest exit, with the farthest point.
- Both are ordinary clash tests (templates *Headroom* and *Egress* in Clash Detective): status, assignee, comments, viewpoints, Update All, HTML / BCF reports, and the AI tools work on them; hidden items are left out.
- **AI connection, part 2**: `capture_view` sends the 3D view to the assistant as an image (optionally zoomed to elements, the whole model or a standard view); `get_clash_results`, `update_clash_results` (status, assignee, comment, group), `focus_clash` (two elements highlighted, camera on the clash) and `export_clash_bcf`. Images pass through the Claude Desktop bridge too.
- **Materials window**: Render › Materials opens its own window, as tall as the application window, with a **wide list** and real **texture thumbnails** (cached in the library, updated when a map changes), a filter box, and "PBR · 5 maps · used ×3" under each name.
- **Save a material**: *★ Save to my library* / *✔ In my library* right in the editor, and **Save as file…** - a MaterialX file with its texture maps copied next to it, for another computer, a colleague or Blender / Maya / Houdini / Omniverse.
- **MaterialX import**: ambientCG names are cleaned ("WoodFloor051_1K_JPG" → "WoodFloor051"), the texture maps are **copied into your library** (deleting the downloaded folder no longer breaks the material), and the imported material is selected and scrolled into view.
- **AI connection window** redesigned: switches, status pill, endpoint and token with show / copy / new, one tab per client with numbered steps, and the list of tools the assistant can use (blocked ones greyed out when *Allow changes* is off).
- **Cancel** next to the loading bar: a large file opened by mistake can be stopped (the loading thread stops too).
- **Notifications**: a bell in the status bar keeps the recent messages and errors (with a counter) after the pop-ups disappear; copy all.
- **Keyboard shortcuts** window (F1, Help › Shortcuts), with the configurable ones as set in Settings.
- **The bottom panel starts lowered** (Find Items no longer takes a quarter of the screen at start); your choice is remembered.
- **Status bar fits at any size**: at 125 % / 150 % interface size or on small screens the panel tabs switch to icons; ribbon labels shrink instead of being hyphenated ("Prope-rties").
- **New application icon**: blue tile with an isometric cube (same mark as the start page), sharp at every size from 16 to 256 px - window, taskbar, exe and installer.
- **CI**: clippy may not get new warnings (baseline 242), new .rs files must be rustfmt-formatted, Dependabot weekly updates; the release clean-up keeps the 3 newest versions by version number and no longer marks the release as failed.

## 0.28.4 - 2026-11-26
- **AI connection (MCP server)** - Share › AI connection: a local Model Context Protocol server (off by default, only on 127.0.0.1, protected by a token) lets AI assistants work with the open model. Tools: model info, find elements (category, level, property / value, text), get properties, get / set selection, hide / show / isolate, zoom, set property (undoable), list / run clash tests, run Rhai scripts, open a model. *Allow changes* off = read-only.
  - Ready-to-copy setup for **Claude Code** (`claude mcp add …`), **Claude Desktop** (`ManageBIM.exe --mcp-stdio` bridge), **OpenCode**, **VS Code / Copilot** and any Streamable-HTTP client; local **Ollama** models work through MCP clients such as OpenCode, Continue, Open WebUI or LM Studio.
- **MaterialX import / export fixed**: standard `.mtlx` files now import - ambientCG / GPUOpen / Substance exports with `surfacematerial`, `standard_surface`, `open_pbr_surface`, `UsdPreviewSurface`, `gltf_pbr`, node graphs, `image` / `tiledimage` / `normalmap` nodes, `fileprefix` and displacement; missing AO / roughness / height maps are picked up from sibling files. Imported materials go to **your library**. Export writes standard MaterialX 1.39 (OpenPBR + image nodes) that other tools can read, and the material name survives the round trip. Older ManageBIM `.mtlx` files still open.
- **Linux AppImage and FreeBSD packages** are published again with every release.

## 0.28.3 - 2026-11-25
- **Point clouds**: no more flicker or jumps while zooming (points are no longer dropped during camera moves unless the GPU is slow; gentler wheel zoom, capped point size); **density in the status bar** (☁ Points %) and a Point Cloud button in Analyze › Scan; **automatic classification** (ground / low, medium, high vegetation / buildings) for LAS / LAZ without classes and for E57 - each E57 scan split by class.
- **Materials**: ambientCG / freepbr ZIPs import reliably (ZIP64 archives, clear message for unsupported compression) and *Import Lib* accepts ZIPs; every import (ZIP, folder, images, .bimmat, MaterialX, Excel) is saved to **your library** (★ in the list) and edits to library materials are saved there too.
- **Ribbon fits the window**: no horizontal scrollbar; buttons narrow automatically, tabs shrink, and a tab that still does not fit switches to icons (names in tooltips).
- **Linux / FreeBSD builds**: the only failing test (a Windows-only path in the MaterialX test) is fixed; failures are now reported as annotations.
- **New open formats, with the properties of every object**
  - **3MF**: units, build items, components (also in other model parts), base materials / colour groups, model and object metadata; supports hidden by default.
  - **CityJSON / CityJSONSeq** (`.json`, `.city.json`, `.jsonl`): every city object with its attributes (nested ones flattened), highest LoD only, semantic surface colours (roof, wall, window…), parts under their building, geometry templates, appearance materials.
  - **ifcJSON and ifcXML** (IFC2X3 / IFC4 / IFC4.3): converted to IFC STEP with the official buildingSMART EXPRESS schemas, then read like any `.ifc` - same geometry, property sets and levels; inverse relations written inside objects (isDefinedBy…) become real relationships.
  - **3D Tiles 1.1 / 1.0** (`tileset.json`, `.glb`, `.b3dm`, `.cmpt`): REPLACE / ADD refinement, external tilesets, tile transforms, RTC_CENTER, batch tables as properties; ECEF models shown upright in a local East-North-Up frame with the WGS84 position.
  - **USD ASCII** (`.usda`): prims and transforms (xformOpOrder), meshes and Cube / Sphere / Cylinder / Cone, displayColor / displayOpacity, metersPerUnit and upAxis, customData / assetInfo / custom attributes as properties, `@file.usda@` references. Binary .usdc / .usdz get a clear message.
  - **LAZ** point clouds open directly (LASzip decompression built in, no CloudCompare needed).
- **Richer existing formats**
  - **LAS / LAZ**: one tree item per **classification** (Ground, Building, Vegetation, Water…) with intensity, returns, GPS time and height range - hide or isolate classes.
  - **DXF**: block **attributes** (ATTRIB) and **XDATA** become properties; a TAG / NAME attribute names the element.
  - **PLY**: faces split into elements by object_id / segment / label / material_index, face and vertex properties (confidence, quality…) and header comments as properties; face colours.
  - **glTF**: **EXT_structural_metadata** + **EXT_mesh_features** - one mesh with several objects becomes several elements, each with its row of properties.
- **Geometric diff between revisions**: Compare now measures how far every surface moved (both directions) for changed elements - "Max deviation 300 mm (mean …)" - and shows a **deviation heatmap per triangle** (green in place → red at the scale, automatic or in mm) with a legend. Elements reshaped inside an unchanged bounding box are detected too.

## 0.28.2 - 2026-11-25
- **Export ribbon**: IFC, GLB and BCF have proper file-format icons (document with a coloured IFC / GLB / BCF tag) and are now also in the Export tab (*Open standards*), not only in BIM.
- **Coordination objects are no longer created by surprise**: Clearance / Void / Placeholder in the ribbon open the window with a *New … — Create / Cancel* bar; nothing is added until you press **Create**.
- **New ViewCube**: light-shaded cube with chamfered edge / corner zones (26 directions), labels that turn with the faces, a **compass ring** with N / E / S / W and ticks, Autodesk-style **arrows to the neighbouring faces** when you look straight at a face, Home / PERSP as small pills.
- **Viewpoints vs View Templates**: a new viewpoint no longer silently links to template #1; each viewpoint stores its own look (style, grids, levels, section caps, colours) and comes back exactly as saved. Templates apply only what their *Applies* boxes say; renaming / deleting a template keeps the viewpoints right; applying a template no longer leaves a viewpoint marked as active.
- **Multi-view drawing window** (Annotation › Multi view): choose the views (Front, Right, Back, Left, Top, **Bottom**), the **spacing** (Auto or a value in metres) and titles; live sheet preview with the spacing shown; one button exports PDF / DWG / DXF. Labels no longer run into the next view.
- **Property editor** (Export › Properties, BIM › Properties): pick elements, then fill the **standard IFC property sets** for their class (Pset_WallCommon, Pset_DoorCommon, Pset_WindowCommon… plus Manufacturer, Warranty, Condition, Service life, Environmental) with the right controls (TRUE/FALSE, lists, numbers), or add **custom** sets and properties. Standard values are exported to IFC with their real types (IfcBoolean, IfcThermalTransmittanceMeasure, IfcInteger…).
- **No more lost properties**: overriding an existing property (e.g. FireRating) used to strip it from every element of the model; now only the chosen elements change, and removing the override brings the original value back.
- **Point clouds**: round points with relief, **real point size** (close up the points grow and close the gaps), colour by **Elevation** or Grey, clean look in Hidden-line / SSAO styles (points were inked black); **Measure snaps exactly onto scan points**.
- **Walk path drawing**: drag points to move them, click on the line to insert, right-click a point to delete, Shift for 45°, clicks on a wall drop to the floor; start / end markers, direction arrows, segment lengths and a live preview of the next segment.
- **AutoCAD / Plant 3D / Civil 3D add-in**: objects of other applications (Plant 3D steel members, footings, gratings, equipment; Civil 3D surfaces, corridors, pipes; Architecture / MEP) now send the properties shown in AutoCAD's **Properties palette**; curved geometry is faceted finer (2 mm – 5 cm, 15°), so tanks and large pipes stay round. Plant 3D projects without drawings or links no longer report an error.
- **.bimd is self-contained**: DWG / DXF overlays and the texture images of the materials in use are packed into the file and unpacked on open.

## 0.28.1 - 2026-11-25
- **Move and rotate coordination objects with a gizmo**: in the Coordination objects window choose **Resize** (arrows on the faces), **Move** (X / Y / Z arrows) or **Rotate** (blue circle around the vertical axis, angle shown; Shift snaps to 15°). Objects now have a **Rotation** (also as a number, with 0° / +90° buttons); clash detection, the IFC export and Revit / Navisworks use the rotated box.
- **Coordination objects in Revit and Navisworks - display only**: *Send to Revit / Navisworks* writes the visible clearance zones, voids and placeholders; in Revit (**ManageBIM › Coordination**) and Navisworks (**ManageBIM** window › Coordination objects) a **preview window** lists them with a top view and checkboxes, then shows them as transparent boxes coloured by type. Nothing in the model is cut or changed; a new send replaces (Revit) or hides (Navisworks) the previous objects. The 0.28.0 command that cut voids into walls is removed.
- **Compact add-in ribbons**: Revit shows two large buttons (*Send to ManageBIM* and *ManageBIM*) and the rest as small stacked buttons; Navisworks keeps only *Send to ManageBIM* and *ManageBIM* in Tool add-ins. The **ManageBIM** button opens a window with every command, grouped, each with a short description.
- **All Plant 3D properties after Send**: empty Plant 3D fields are kept (they were dropped), the **line** data (Line Number, Service…) is read from the related Line Group, and the equipment of a nozzle is added. ManageBIM also completes the sent model from the project database **Piping.dcf** (the same properties as opening the DWG directly), without duplicates.
- View templates pill under the ViewCube stays inside the 3D view (the right arrow was cut off); the Coordination objects window opens away from the centre of the view.

## 0.28.0 - 2026-11-24 (stable)
- **Professional interface**
  - Ribbon buttons show their **full name** on one or two lines (no more "Clearan…", "Pick fa…"); slightly larger buttons.
  - **Vector icons everywhere**: 15 ribbon icons that showed as an empty square now have a real icon, coloured by role (green clearance, orange void, violet placeholder, yellow auto).
  - **One notification at a time** (the newest, errors first) with a **+N** counter, instead of three stacked over the model.
  - **Level labels** stay above the navigation bar and never overlap each other.
  - Removed duplicates: the **Cut View** group is only in Annotation (it was in Sections too); the **Highlight plane** checkbox is gone - the chosen face of the section box is always shown light green. Sections has a **Box outline** button instead of the reversed "Hide section box" checkbox.
  - **One language on screen**: the script builder and the script manual follow the interface language (they were in Romanian in the English interface).
- **Coordination objects edited in 3D**: with the Coordination objects window open, the selected object shows arrows on its six faces (drag to resize, like the section box) and a centre handle to move it.
- **Voids sent to Revit**: approved provisions for void are written for the Revit add-in (*Send voids to Revit*); the new **ManageBIM Voids** command in Revit 2023 - 2026 cuts them into the host walls (rectangular opening) and floors / roofs (shaft opening), in shared coordinates. Not yet tested inside Revit.
- **Multi-view drawing** (Annotation › Multi view): Front, Right, Back, Left and Top views of the section box on one drawing, like an Inventor sheet, with view titles. **DWG / DXF at 1:1 in model space** - the Front view stays in real coordinates; or PDF on a sheet.
- **DWG overlay lands exactly where it was cut**: the cut plane is now stored as hidden text inside the drawing itself (survives renaming, DWG conversion and saving in AutoCAD); Back / Right views were placed on the wrong side of the origin and an extra offset could move the drawing - both fixed.
- **Path trace**: large window with the **live preview** next to the settings; **light bounced from lamps** (walls lit by a lamp light the floor and ceiling); fixed **Spot lights that lit nothing** in the final render (the cone was measured the wrong way).
- **View Templates** redesigned: Ctrl+N number, summary of what each holds, **Update** with the current view, move up / down, and **Applies** choices (Camera, Visibility, Section, Style, Colours) like Revit's Include; the camera flies to the view.
- **Check for updates**: at start-up (can be turned off in Settings) or from Ctrl+K; a new version shows an **Update** button in the status bar that downloads and starts the installer.
- **CI**: the GitHub release is published when Windows and the setup build, even if the Linux / FreeBSD builds fail (they blocked every release before).
- Code health: the Script Library and Path trace windows moved out of `ui.rs` into their own modules. 5 new tests.

## 0.27.32 - 2026-11-24
- **Coordination objects** (Coordination tab), like in Navisworks / Solibri:
  - **Clearance zones**: maintenance / access space around the selected equipment (adjustable margin, 0.6 m by default).
  - **Provision for void**: proposed openings for services through walls and slabs. **Auto voids** finds every pipe, duct or cable tray that really crosses a wall or slab (not those running along it) and proposes a void with a margin, recording the host element.
  - **Placeholder volumes**: space reserved for equipment that is not modelled yet, or a corridor for a route.
  - They form a model **"Coordination objects"** that appears in the Selection Tree, Properties, Find and **Clash Detective** (one click creates the test "Coordination objects vs model"), are saved in the project and exported to IFC (IfcBuildingElementProxy with the PredefinedType property). A window lists them with size (mm), centre, status (Proposed / Approved / Rejected / Built), discipline, host and notes, with show / hide, zoom and delete.
- **2D drawings from the section box, like Inventor drawing views**:
  - **Pick face** (Annotation / Sections › Cut View): hover a face of the section box - it turns light green - and click it; the drawing is made from that face (Top, Bottom, Front, Back, Left, Right). The separate orange plane is no longer needed (the cut plane is light green too).
  - The drawing now shows the **visible edges** beyond the cut (the real edges of the shapes, no mesh diagonals) and optional **hidden lines** dashed, besides the thick cut outline, hatch, levels and dimensions.
  - Line weights like a technical drawing in the PDF (cut 1.1 / visible 0.55 / hidden 0.4 dashed / hatch 0.25) and a HIDDEN linetype layer in DWG / DXF. The coordinates stay exact: an exported DWG attached back as an overlay lands in the same place.
  - New **2D Drawing Preview**: cream sheet with frame and title block, resizable, zoom with the wheel, pan by dragging, double-click to fit, toggles for visible edges / hidden lines / hatch / dimensions, PDF and DWG buttons.
- **Hidden line visual style fixed**: it showed only the outer silhouette on white, so the building almost disappeared. Now all the edges of the shapes are drawn in black with a very light grey shading by face orientation, like a technical drawing. The help text in the corner of the view is readable on light backgrounds.
- **Lights**: removed the thin range circles around the selected light.
- **Installer redesigned** (all in English): numbered steps with progress, a banner and feature cards, component cards, a real percentage while installing and a clear finish page. **Choose the install folder** with **Browse…** (warns about folders that need administrator rights); upgrades reuse the folder of the previous installation and uninstall works from any folder.
- 8 new tests (hidden-line removal, coordination objects and voids).

## 0.27.31 - 2026-11-24
- **Rotating a light always works**: dragging a Rotate circle on a **Point** light (the type created by Place in 3D) turns it into a Spot light so it can be aimed - before, nothing happened because a point light has no direction.
- **New lights are created above the model**, aimed down at the roof, so the light and its pool are visible at once (before they were placed inside the building, at its centre).
- **No limit on light power**: the Lux slider goes to 10 000 (logarithmic) and any larger value can be typed; range up to 100 km; sun intensity up to 10.
- **Sun & sky in the Lighting panel**: brightness, ambient light, sun intensity, shadows, sun position (manual or by date / time / location), contact shadows and edges - moved from the separate Lighting window, which is gone. A "Sun on" switch turns the sun off for interiors. View › Lighting opens the same panel.
- **Bottom panels laid out in columns and kept small**: Lighting shows Sun & sky and Lamps side by side, lamp cards are placed next to each other; Lighting, Render Image, Project, Section, Measure and Coordinates scroll inside the panel instead of pushing it up over the 3D view. The bottom panel is at most half the screen (65% when maximised); floating panel windows open at most ~60% of the screen and no longer grow past it.
- **Professional PBR materials by default**: the app now ships with 28 scanned materials from **ambientCG (CC0, free for commercial use)** - concrete, exposed concrete, brick, plaster, gypsum, steel, aluminium, galvanized and stainless steel, copper, oak, dark wood, parquet, ceramic tiles, red clay roof tiles, asphalt, grass, marble, granite, travertine, paving stones, carpet, fabric, porcelain, corrugated steel - each with colour, normal, roughness, metallic, AO and height maps (1K, ~84 MB in the installer). They replace the simple built-in materials with the same name, so "Auto by IFC type" uses them at once; the old procedural textures from `gen_pbr_library` no longer override them (your own materials still do). A 2K version can be downloaded from Render › Materials. Maintainers: `cargo run --release --bin fetch_pro_library` fills `third_party\pbr-library`, which `tools\make-setup.ps1` includes.
- Fixed: the Create Light menu stayed open after choosing a type.

## 0.27.30 - 2026-11-24
- **Light rotation with the gizmo works**: dragging a Rotate circle no longer orbits the camera at the same time (the circles used to run away from the cursor), the grabbed circle stays active for the whole drag, and the angle follows the mouse around the circle (ray / plane intersection) instead of only horizontal movement. The circle colour shows the axis it turns around (blue = Z, green = Y, red = X); the current **Azimuth / Tilt** is shown under the light while rotating.
- **Spot and Distant lights are aimed in the 3D view in real time**: the GPU shader now uses the light direction and the spot cone (before, every light was drawn as a point light, so rotating had no visible effect). The spot cone and the direction arrow are drawn in the viewport. New **Aim** fields (azimuth / tilt, ⬇ straight down) in the Lighting panel.
- **Lights are clearly visible in 3D**: glowing bulb marker with rays in the light colour, readable label on a dark background, disabled lights shown greyed out. **Click a light in the 3D view to select it** and show its gizmo.
- Fixed: lights with **Range 0 (unlimited)** disappeared in the 3D view (the range was sent to the GPU as 0.1 m).
- **Night mode in the viewport**: dark sky, sun and ambient off - the lamps light the model (before, Night only affected the offline render). Lamps also add highlights on glossy surfaces and light the Concept style.
- **Path trace**: fixed **Distant lights shining from the wrong side** (lit back faces, inverted shadows). Point / Spot lamps have a small bulb size and Distant lights a small angular size, so their shadows have **soft, realistic edges**.
- **bSDD classification window** (BIM › bSDD, or the command palette): the button used to open the Properties panel. Now a dedicated window with two tabs - the **Local catalogue** (table with search, remove, import / export) and **bSDD online**: live search in the buildingSMART Data Dictionary (IFC 4.3, Uniclass, ETIM, NL-SfB, … with a dictionary filter), assign a class to the selected elements (code, name and URI are saved), ⭐ keep a class in the local catalogue for offline use. Shows the current classifications of the selection and can clear them.
- **Classifications are exported to IFC** as `IfcClassification` + `IfcClassificationReference` + `IfcRelAssociatesClassification` (with the bSDD URI as Location) - they were only written as a property set before. Classifications read from an IFC file are exported back the same way.
- Classification CSV: fixed broken diacritics and "—" (the file was read byte by byte), `""` quotes inside fields, Excel files with `,` separator or a UTF-8 BOM; the exported CSV opens correctly in Excel.
- 9 new tests (light aiming, bSDD parsing, CSV, IFC classification references, Distant light direction).

## 0.27.29 - 2026-11-24
- **Light gizmo with Move / Rotate modes** (like Navisworks): a **Move** button uses the X/Y/Z arrows to move the light; a **Rotate** button shows three thick circles (XY → Z axis, XZ → Y, YZ → X) that you drag to aim the light. Previously the thin range circles were hard to grab and rotation was not discoverable.
- **No more limited light range**: radius 0 means unlimited (no distance falloff) in both the GPU viewport and the offline render; the range slider now goes up to 5000 m.
- **Night scene**: a "🌙 Night" toggle darkens the sky and reduces ambient light so the lamps in the model light the scene like in the Navisworks example.
- **Local classification catalogue (D6)**: a bSDD / Uniclass / OmniClass panel in the BIM tab with search and one-click assignment of a code to the selected elements (saved as a property "Classification" and exported to IFC). The catalogue can be imported/exported as CSV or JSON. IDS 1.0 import, export and validation were already present in Model Checker.

## 0.27.28 - 2026-11-24
- **Single BIM ribbon tab**: all BIM operations (IFC export with MVD, category-to-IFC-class mapping, bSDD, IDS check, COBie, properties, quantities, glTF, BCF, Navisworks sets) are now in one **BIM** tab. Removed duplicates from Export / Share.
- **IFC MVD export**: choose Reference View, Design Transfer View, Coordination View 2.0 or Site View before export; the chosen view filters which property sets are written and is recorded in the IFC header.
- **IFC class mapping** (like Revit): settings table Source Category → IFC Class Name / IFC Type, used for geometry that does not come from IFC (STEP, OBJ, glTF, DWG). "Not Exported" skips a category. Import/export the table as CSV (compatible with Excel).
- **Light rotation on the drawn range circles**: the XY / XZ / YZ action circles of a Spot/Distant light are now rotation tracks - drag one to rotate the direction around the circle's normal. Increased the GPU light intensity so the falloff is clearly visible in the 3D model.

## 0.27.27 - 2026-11-24
- **Lights illuminate the 3D model in real time**: point lights are now sent to the GPU shader (up to 8 lights with position, colour, power/lux and range), so changing the lux or colour immediately changes how the model is lit - like the Interactive Ray Trace in Navisworks. Previously the lights only affected the offline path trace.
- **Fixed gizmo dragging**: dragging an X/Y/Z arrow no longer orbits the camera at the same time. The arrows are shorter for easier handling, and Spot/Distant lights have a **rotation ring** - drag it to turn the light direction around its position.
- The light marker, colour and lux label update live in the 3D view.

## 0.27.26 - 2026-11-24
- **Fixed light deletion**: the per-row 🗑 button removed the selection instead of the light; **Remove** did nothing when no row was selected. Both now delete the light correctly.
- **New lights are created at the centre of the model** (2 m above it), not at the camera, so they are immediately visible in the scene; the camera zooms to them. Added a **🎯 Focus** button to fly to a light created far away in an older project.
- **Much larger UCS gizmo**: arrows are 3x longer and thicker, with bigger labels, a 3x larger hit area and markers that scale with the light's power. The light's colour / lux / range changes update the 3D marker immediately, and the label shows the name and lux value.

## 0.27.25 - 2026-11-24
- **Fixed the light gizmo in the 3D view**: the previous marker was only a flat painted dot, so the added light was not visible or movable. Lights are now real visible entities with a UCS gizmo - arrows for X (red), Y (green), Z (blue) that you grab and drag with the mouse.
- The three action circles (XY / XZ / YZ) show the light's range; the centre dot scales with the power (lux), and the label shows the name and lux value. Changes to colour / power / range update the 3D marker immediately.
- Spot / Distant lights also show their direction axis in the viewport.

## 0.27.24 - 2026-11-24
- **Lighting like in Navisworks**: a dedicated **Render › Lighting** tab with **Create Light** (Point / Spot / Distant), a light list, and full controls for **lux (power)**, range, colour, position, target and cone angle. Lights are saved in the project.
- **Lights can be placed and moved in the 3D view**: the **Place in 3D** tool drops a point light where you click on a surface; lights are drawn as markers in the viewport, can be selected by clicking the marker and moved by dragging it with the mouse (Esc returns to Select). A Lighting button was added to the Render ribbon.
- Three light types in the path trace: point (inverse-square falloff), spot (cone with soft edge aimed at a target) and distant (parallel rays, like the sun), all with shadows and GGX highlights.

## 0.27.23 - 2026-11-24
- **Photorealistic renders**: the offline renderer now supports a real environment map - load a Radiance `.hdr` or an equirectangular PNG/JPG photo and the sky is replaced with real light and reflections. Added with intensity, rotation, sun direction, exposure and a choice of Outdoor / Studio / Sunset when no image is loaded.
- **Point lights in the model**: add lamps at the scene origin or at the centre of the current selection, then edit position (X/Y/Z), colour, power and radius. They are saved in the project and used by the path trace render with shadows and GGX highlights.
- **Richer PBR textures**: the local library was regenerated with multi-octave detail - pores and stains in concrete, veins in stone, irregular mortar and wear in brick, growth rings and knots in wood, grout and glaze variations in tiles, brushing and scratches in metal, woven threads in fabric. Stronger normal maps and AO. The old user library is replaced (a `.old` backup is kept).
- **Materials window**: the editor is now beside the list and assignments are in a third column, so everything is visible at once.
- **Full detail in 3D**: new option in Settings › Appearance disables the adaptive LOD while the camera moves. The PNG / path trace render always used the full model.

## 0.27.22 - 2026-11-24
- **OpenPBR / MaterialX (subset)**: materials now store `coat` (clearcoat), `coat roughness`, `sheen` and IOR. The Materials window was rebuilt with clear sections (Surface, OpenPBR Surface, Texture maps, Assignments, Library) and a bigger albedo preview. Import / export `.mtlx` MaterialX reads and writes OpenPBR Surface nodes, their parameters and image paths (simple materials - no full graph evaluation, no C++ dependency).
- **Professional path tracing**: image-based lighting with three environments (Outdoor / Studio / Sunset), adjustable intensity and rotation; GGX microfacet BRDF with Fresnel and IOR instead of Blinn-Phong; clearcoat and sheen layers; importance-sampled reflections and 4 bounces; ACES filmic tonemapping (the PNG export and the preview now look the same).
- **Lights**: the Path trace window has controls for environment type, intensity, rotation, sun azimuth / elevation / power and exposure. The sun direction, intensity and exposure from Render settings are now actually used by the offline render.

## 0.27.21 - 2026-11-23
- **Fixed PBR zip import**: packs from freepbr.com / Poliigon with names like `Metal063_2K-PNG_Color.png` were rejected with "no colour map found" because "Metal" in the material name was detected as a metallic map. Roles are now read from the **last words** of the filename; the OpenGL normal map is preferred over DirectX; `_Color`, `_Albedo`, `_BaseColor`, `_Metalness`, `_NormalGL`, `_Roughness`, `_Displacement` are all recognised.
- **Fixed "Not enough GPU texture layers"**: only materials actually used in Assignments load their textures (before, the whole library did). Layer limits raised to 192 at 512 px, 64 at 1024 px, 16 at 2048 px; the error message now explains what to do. The PBR layer index moved into the second material byte, so 127 material pairs can be addressed.
- **Complete PBR material library**: `cargo run --release --bin gen_pbr_library` generates 28 local, licence-free PBR materials (albedo, normal, roughness, metallic, AO) for all common BIM types and installs them in the user library at `%APPDATA%\ManageBIM\Materials\PBR Library\` (about 26 MB). A portable copy is written to Downloads as `ManageBIM-PBR-Library.bimmat`. Materials with the same name replace the built-in ones, so they are applied by "Auto by IFC type" by default.

## 0.27.20 - 2026-11-23
- **Proper PBR materials**: importing a PBR pack (freepbr.com, ambientCG, Poly Haven - .zip or unzipped folder) now keeps **all six maps** (albedo, normal, roughness, metallic, AO, height). Previously only the colour map was kept; roughness and metallic were reduced to one average value and the normal map was discarded.
- **PBR rendering**: the two packed GPU layers feed a shader with **per-pixel normal mapping, roughness and metallic** (in the Realistic style), and the CPU path tracer uses the same maps. The albedo, normal, roughness, metallic, AO and height images can each be replaced or removed individually from the material editor.
- **Adjustable at last**: sliders for **Normal strength**, **Roughness ×** and **Metallic ×** (0..2) with a reset button; changing them updates the GPU layers immediately. A real **albedo preview** is shown in the material editor instead of just a colour swatch.
- **Auto-assign after import**: a dialog asks where to apply the imported material - the current selection, all visible items, by IFC type, or later. Material names are cleaned ("white-gold-ue-xqucc9" → "White gold").
- **Texture resolution**: new option in Settings › Appearance - **512 / 1024 / 2048 px** for the PBR texture array. At 2048 the layer count is reduced (12) to keep GPU memory under control; at 1024 it is 28, at 512 it is 64. Changing the resolution reloads all textures.
- Fixed: importing a PBR pack added the material but never applied it; the "Texture size" field was the only thing you could adjust.

## 0.27.19 - 2026-11-23
- **Path trace with materials**: the CPU render now uses what you see in the 3D view - assigned materials and colour overrides, image textures and the brick / tile / wood / stone / grass / panel patterns, gloss (sun highlight + real reflections of the scene), metal and **glass** (light and the view pass through, soft tinted shadows). Hidden elements are no longer rendered and the **section is respected**. New "🎨 Render with materials" option in the Path trace window (materials are added automatically by IFC type when none are assigned).
- **Render Image with materials**: the "🎨 Render with materials" option is now also in Render › Image (before it existed only for video) - the PNG is made in the Realistic style with materials, without the blue selection tint, and the 3D view goes back to how it was. The path-trace PNG export adds the `.png` extension when it is missing.
- **Export glTF / GLB** (Export › 3D): geometry, colours and PBR materials as in the 3D view, Model › Level › Element hierarchy, GUIDs and all BIM properties (Blender: Object › Custom Properties) - for Blender, Rhino 8, Twinmotion, Unreal, Enscape, 3ds Max. With a selection only the selected items are exported.
- **glTF import**: reads the Custom Properties / `extras` (Blender, ManageBIM GLB) as element properties, including GUID, type and level; fixed external buffers with encoded names (only `%20` was decoded).
- **Open dialog**: FBX added to the 3D meshes filter, new point cloud filter (E57, LAS), `.ifczip` in the IFC filter. Clear instructions for Blender (.blend), Rhino (.3dm) and SketchUp (.skp) files; the old SketchUp message recommended DAE, which is not supported.
- **Quantities**: the Length of diagonal walls, beams and pipes is measured along the element (it was the X / Y bounding box: a 10 m wall at 45° gave 7.07 m).
- **Stability** (from a full audit):
  - No more crash when a clash test is deleted, or a project is closed / opened, while a test or Update All is running; Duplicate / Delete are blocked while tests run.
  - Viewpoint reports: no crash if a viewpoint is deleted during the export, no endless wait when the window is minimized (stops with a message, the pages made so far are saved).
  - Model loading, video export and path trace can no longer stay "in progress" forever after an internal error (autosave kept off, no new render possible); errors are reported instead.
  - Damaged DWG / DXF overlays no longer close the app when the project opens; corrupt DXF arcs no longer hang it; corrupt `.bimc` caches can no longer allocate gigabytes; E57 files with short colour streams load in grey instead of failing.
  - Scripts: a runaway `loop {}` stops with an error instead of freezing the app; selecting many elements from a script is fast (was quadratic).
  - Projects: camera / clash values that are not numbers are cleaned before saving (the project could not be reopened), task dates and render sizes are validated on open; the video frame queue is bounded (memory with 4K supersampling); the clash sort by distance is safe with invalid values.
  - `crash.log` keeps at most ~1 MB.

## 0.27.18 - 2026-11-23
- **Clash Detective (Navisworks style)**:
  - Results can be **sorted by any column** (click the header: ascending, descending, test order); the choice is remembered.
  - **Item 1 / Item 2 panel** under the results: name, model, type, level, GUID and all properties of both elements, with Select / Zoom / Hide.
  - **Saved viewpoint per clash**: 📷 Save viewpoint stores the camera on the result; selecting it again (and the BCF / Navisworks viewpoint export) uses that view. Kept when the test is re-run.
  - **Animate transitions**: the camera flies smoothly to each clash (can be turned off).
  - **Highlight colours** of Item 1 / Item 2 and the **transparency of the dimmed elements** are configurable (🎨 Colours).
  - The **PDF clash report** now continues on as many pages as needed (it stopped after the first page), with page numbers; long element names no longer overlap the next column.
- **Render: Intel Open Image Denoise** (Apache 2.0, bundled in `oidn\`): the path trace is denoised at the end using albedo and normal buffers - clean images with far fewer samples.
- **Render quality**: soft sun shadows, sky light with ambient occlusion, anti-aliasing per pixel, 16:9 and 4:3 formats (1920 px). Fixed: the sky and the sky light used Y instead of Z as "up", and back-facing surfaces were rendered black.
- **Visual script builder** easier to use:
  - Property and value **drop-down lists from the loaded model**, with the number of elements.
  - **Preview** on each step ("Will select 124 elements", "Will find 37 of 412 without FireRating").
  - **Ready-made scenarios** (📋 Templates), **📂 Open** a saved scenario to edit its steps again, **📁 Browse** for the export files, fields with problems marked in **red** and Run disabled until they are fixed, a plain-language explanation on every step.
  - Fixed: "Select by IDs" selected nothing (Rhai integers are 64-bit) and "Create clash test" failed with a whole-number tolerance such as 10.
- **Status bar**: the length unit menu now offers m / mm / in / ft (same as Settings) and shows an **OSNAP** on/off indicator (click or F3).
- **3D background** choice in Settings › Appearance: Theme, White, Grey, Black, Sky.
- **Interface polish**: thin floating scroll bars, roomier window margins, quicker and wider tooltips, section titles in Settings.

## 0.27.17 - 2026-11-23
- **Coloured ribbon icons**: icons are coloured by what they do (files yellow, export blue, delete / clash red, measure green, view purple, section orange, search teal). Can be turned off in Settings › Appearance.
- **Selection highlight**: colour (picker + 5 presets) and strength (20–100%) configurable in Settings › Selection, saved between sessions.
- **Recent commands**: the command palette shows the last 5 commands used at the top when the search box is empty.
- **Quick UI size** buttons 90 / 100 / 125 / 150% next to the Interface size slider.

## 0.27.16 - 2026-11-23
- **Visual script builder**: editor de scripturi fără cod — adaugi pași dintr-o listă (Select by property, Find missing data, Set property, Create clash, Zoom, Export), completezi câmpuri în GUI, vezi codul Rhai generat, rulezi și salvezi ca `.rhai`. Pașii pot fi reordonați (↑/↓) și șterși.
- **Manual de scripturi în română**: reguli de sintaxă explicate simplu + toate cele 9 funcții cu descriere, exemplu și efect în aplicație — direct în fereastra Script Library.

## 0.27.15 - 2026-11-23
- **Tab Future înlăturat** (era colorare/scale, nu modelare); markupuri profesionale (paletă BIM, greutăți, Undo/Clear), View Template legat de viewpoint, split-view cu toolbar unic, duplicaturi din ribbon eliminate, web viewer restilizat.

## 0.27.14 - 2026-11-23
- **Tab „Future"**: colorare non-distructivă a elementelor pe tip IFC (Walls, Columns, Slabs, Beams, Doors, Windows, Roofs, MEP) cu color picker; buton „Clear future". Modelul sursă nu se modifică niciodată.
- **Modelare stil SketchUp**: scale per-element pe axe (Thickness X/Y, Height Z, factor slider, Reset) — non-distructiv, salvat în proiect.
- **View Templates — rename cu mouse-ul**: buton ✏ inline în dropdown-ul de lângă ViewCube.
- **Add-ins profesioniste**: Revit „Send selection" (comandă nouă, exportă doar elementele selectate); log local `addin.log` în toate cele 3 add-in-uri (Revit / Navisworks / AutoCAD); toate add-in-urile recompilate (Revit 2025, Navisworks 2022–2026, AutoCAD R24/R25).
- **Tab Future scos** (nu era modelare, doar colorare/scale — înșelător); markupurile devin profesionale: paletă standard BIM (7 culori), greutăți Fine/Medium/Heavy, Undo/Clear per viewpoint.
- **View Template legat de viewpoint**: la salvare se memorizează stilul activ, iar la restaurarea viewpoint-ului se reaplică.
- **Split-view toolbar**: bara de navigare e un singur Area global, nu se mai dublează; operează pe jumătatea activă.
- **Ribbon fără duplicaturi**: exporturile (DWG/PDF/Title Block/Overlay/Preview) sunt doar în Annotation; Grids/Levels doar în Grids & Levels.
- **Web viewer**: paletă și colțuri rotunjite consecvente cu aplicația.

## 0.27.13 - 2026-11-23
- **UI tuning (stil Mitcad)**: colțuri rotunjite centralizate în `theme.rs` (`RADIUS_SM/MD/LG`) — butoane ribbon cu contur fin pe hover/activ, grupuri de ribbon cu border, tab-uri tip „pill", panouri dock rotunjite, ferestre/menu consecvente. Fără rescriere, fără schimbare funcțională.
- **Split-view reparat**: lista de geometrie e acum per-viewport (capturată în callback), nu partajată în renderer — nu mai dispar elemente din prima jumătate când miști camera în cealaltă. Modelul rămâne complet în ambele panouri.
- **PDF Clash Report**: buton „PDF" în Clash Reports → raport A4 landscape cu antet, tabel de rezultate (status, severitate, elemente, distanță) și cartuș, folosind același scriitor PDF ca plansele.
- **View Templates — preset complet de lucru**: salvează camera 3D, vizibilitatea, secțiunea, stilul vizual, culorile/overrides, selecția, măsurătorile, filtrul de viewpoint, grilele/nivelurile și o notă. Navigare rapidă: selector lângă ViewCube, butoane ◀ ▶ (wrap-around), **Ctrl+1…9** pentru salt direct, template **★ default** aplicat automat la deschiderea proiectului, buton **⧉ Duplicate**. Se salvează în `.bimr`/`.bimd` (compatibil cu proiectele vechi).
- **Clash — bug fix**: adăugat `SelKind::Selection` — poți alege „Current selection" ca Selection A sau B, deci mergi direct cu elementele selectate în model (înainte nu exista opțiunea și elementele păreau ascunse).
- **Materiale de randare profesioniste**: valori PBR realiste (luciu/metalicitate) pentru beton, oțel, aluminiu, sticlă, lemn, cupru, gresie și apă.
- **Installer & startpage**: paleta prototipului (fundal închis, accent albastru/cyan, carduri cu border), etape în română, buton Finish evidențiat; startpage cu carduri rotunjite consecvente.

## 0.27.12 - 2026-11-23
- **OSNAP îmbunătățit**: tipuri selectabile (Vertex / Midpoint / Edge / Surface), rază reglabilă 6–24 px și **F3** pentru on/off — în Settings și direct în viewport.
- **Unități reale mm / m / in / ft** cu precizie configurabilă (0–6 zecimale); înlocuiește vechiul comutator mm, cu migrare automată a setărilor vechi.
- **Split-view**: două jumătăți în aceeași fereastră (View › Compare), separator trasabil (stretch), cameră + secțiune proprii, link/unlink camere.
- **Keybindings customizabile**: editor în Settings (click → taste → Enter), detectare conflicte, reset per comandă / total.
- **Export în lot**: buton „Batch" în Viewpoints → dosar destinație → PDF + HTML + Excel + BCF, exportate secvențial.
- **Profil de setări partajabil**: `.mbprofile` cu temă, panouri, scări, unități, keybindings; Import/Export în Settings (căile locale nu se preiau).
- **Panel Viewpoints profesionist**: toolbar cu carduri compacte și glife Phosphor, badge colorat pentru status, butoare de acțiune stilizate.

## 0.27.11 - 2026-11-23
- **Tab nou „Annotation"** (imediat după Sections, ușor de găsit): grupuri *Cut & Export* (Cut to DWG, Cut on Sheet, Cut to PDF, 2D Preview), *Cut View* și *Annotations* (Title Block, Grids, Levels, Filled cuts, DWG Overlay). Comenzile sunt și în Ctrl+K sub categoria „Annotation".
- **Secțiunea din cub**: eliminat butonul „Behind edges" — tot ce e în cub de la planul de tăiere încolo se vede direct ca geometrie 3D (shaderul taie la cub și desenează capacul hașurat pe plan); nu se mai desenează liniile aplatizate „preview 2D în 3D".
- **Fereastră mică „2D Section Preview"** de tip minimap, închizabilă, cu liniile reale ale tăieturii înainte de export.
- **Vederea Hidden line stil Rhino 3D**: hârtie albă, suprafețe albe cu umbrire fină și **doar conturul general negru** (fără muchii interne / crease); fundalul viewport-ului devine alb în acest stil.
- **Preview 2D refăcut**: fereastră **fixă, proporțională** (470×340, ~A4 landscape), fundal alb, cu hașură ANSI31, cote în lanț, niveluri, grile și cartuș — ca exportul. Nu se mai întinde pe toată aplicația.
- **Butoane separate în Annotation / Settings** pentru **Dimensions** (cote) și **Levels** (niveluri) în exportul DWG/PDF — le poți debifa pe ce nu vrei.
- **Highlight plan**: rămâne **închis by default** (resetat la fiecare pornire, chiar dacă a fost aprins în sesiunea anterioară) și nu se mai aprinde automat când alegi o față; îl deschizi doar când ai nevoie (buton în Annotation / Settings).
- **Desen tehnic profesional (stil Inventor)**: previewul și exportul DWG/PDF folosesc acum **aceeași sursă** (`section_drawing`) — nu mai există discrepanță. Fără linii „din spate" (BEHIND) nicăieri. Hașura pe materialele tăiate e activă implicit, cu buton de debifare. Straturile DXF au culori coerente (negru pentru tăietură, gri pentru hașură/niveluri/grile, albastru pentru cote) în loc de culori aleatoare.
- **Scara 1:1**: desenul exportat rămâne la coordonate reale (metri) pe plansa cu cartuș; doar cartușul/chenarul sunt în mm de hartie.

## 0.27.10 - 2026-11-23
- **Panoul Viewpoints restructurat**: mâner de drag separat de etichetă — clickul și dublu-clickul (rename) pe nume funcționează sigur, dragul mută în folders.
- **Desen tehnic în 3D**: după ce setezi cubul și planul, muchiile tăieturii (intersecția triunghiurilor cu planul, strict în cub) se calculează și se desenează **solid cian**; ce e în spate se desenează **întrerupt (dashed)** — același limbaj ca desenul din DWG.
- **Cote în lanț în DWG**: sectiunile verticale au acum cote între niveluri consecutive și cote orizontale între axele de grilă (linie de cota + linii ajutătoare + bifa 45° + text), ca într-o secțiune arhitecturală; hașurile, nivelurile, grilele și etichetele rămân neschimbate.
- **Butonul Behind edges curățat**: eliminat afișajul vechi `0%` (poziția planului rămânease blocată și părea parte din buton); funcția Behind edges rămâne activă și desenează corect liniile întrerupte.
- **Vederea Hidden line corectată**: stilul „Hidden line" (View › visual style) randază acum **doar muchiile** — fundal închis cu linii luminoase (contur + crease), fără suprafețe umbrite, ca în AutoCAD / desenul tehnic.

## 0.27.9 - 2026-11-23
- **Viewpoints: clickul funcționează** — `dnd_drag_source` Returna un `Response` cu sens de drag, deci `clicked()` nu se declanșa; acum se folosește `Response`-ul etichetei → click pe viewpoint = go to 3D, dublu-click / click dreapta = rename.
- **Muchiile din spate se VĂD** imediat ce cubul e activ (nu mai depind de highlightul planului, care e inchis implicit); linii punctate albastru, cu contrast crescut.
- **Exportul din spate e complet**: toată geometria din cub (inclusiv elementele ascunse) și muchiile care traversează planul (partea din spate), proiectate pe plan — **strict numai ce e în interiorul cubului** (verificare pe toate 3 axe).
- Prototipul de restilizare UI aprobat e în `docs/prototype/design-preview-actual.html` și intră în planul 0.28.

## 0.27.8 - 2026-11-23
- **Viewpoints ca în Navisworks**: click pe un viewpoint → camera și secțiunea se restaurează imediat în 3D; **click dreapta › Rename** (sau dublu-click) → editare inline, Enter confirmă / Esc anulează.
- **Geometria din spatele tăieturii**: între planul de tăiere și peretele opus al cubului, muchiile reale ale elementelor se **proiectează pe plan și se desenează punctat** în 3D; în DWG/DXF se scriu pe stratul **BEHIND** cu linetipul **HIDDEN** (aplatizate pe planul de tăiere).
- Letățurile adiționale: **Hide section box** (ascunde doar cubul, secțiunea rămâne) și **Behind edges** (pornit implicit), ambele în grupul Cut View.
- **Bibliotecă de scripturi cu interfață grafică**: fereastra Script arată acum 9 scripturi grupate pe categorii, cu **descriere**, buton **▶ Run** și **parametri editabili** (ex. categorie, nivel, toleranță, cale BCF) — nu mai trebuie scris cod Rhai manual. Secțiunea „My scripts" listează fișierele `.rhai` cu Run/Delete.
- **Folder de scripturi alegibil din UI**: buton **📁 Choose folder…** (dialog nativ) + **↺ Default** + buton copiere cale, direct în fereastra Script.

## 0.27.7 - 2026-11-22
- **Overlay DWG la locul tăieturii**: desenul exportat prin „Cut to DWG" revine **exact în planul și la coordonatele de unde a fost extras** (metadate citite din DXF / sidecar). Suport de **plan vertical** (Front/Back → YZ, Left/Right → XZ) și oglindire inversată. Din fereastra DWG Overlay a fost eliminat câmpul „Level" — poziția se păstrează, nu se mai atribuie un nivel.
- **Secțiunea limitată la cub**: exportul DWG/PDF conține **doar ce e în interiorul section box-ului** și numai elementele care prind cubul + planul; segmentele se taie **exact la peretele cubului** (clipping parametric), nu doar se resping.
- **Viewpoint-ul păstrează planul de tăiere**: se salvează/restaurează Cut View (Top/Front/…) și poziția lui, ca la viewpoint-urile Navisworks.
- **Hide section box**: opțiune nouă care ascunde doar sârma cubului și săgețile fetelor în 3D — **secțiunea și exporturile rămân active**.
- **Highlight plan implicit oprit**: se aprinde automat când alegi o față în Cut View.
- **OSNAP-urile și unitățile mm/m/in/ft** rămân în planul 0.28 (nu au fost incluse aici ca să păstrăm stabilitatea).

## 0.27.5 - 2026-11-22
- **Tăietura aliniată cu grila**: planul de tăiere (evidențiere + export DWG/PDF) se fixează automat pe **axa de grila / nivelul cel mai apropiat** — Top/Bottom pe niveluri, Front/Back/Left/Right pe liniile de grilă. Muting grila, planul o urmărește; se poate dezactiva din Settings („Snap the cut plane to grids / levels"). Înălțimea în cubul de secțiune rămâne reglabilă („Cut height in box").
- **Cubul de secțiune e format din planuri**: alegând **Top / Bottom / Front / Back / Left / Right** în meniul Cut View, planul portocaliu stă **exact pe fața respectivă a section box-ului** (0% = pe față) și **o urmează când tragi fața cu săgeata**. Îl poți muta și direct în 3D cu mânerul cu săgeți din centru, iar **exportul DWG / PDF taie exact acolo**. Fără cub activ, vederile se aliniaza la grile/niveluri. În modul Current, planul e la cota reglabilă din cub („Cut height in box").
- **Path trace până la 4096×4096** (opțiuni 2048 și 4096 noi), pe toate nucleele (`rayon`).
- **Timerul se oprește la „Ready"**: secundele rămân înghețate la valoarea de la terminare, nu mai cresc la infinit.
- **Luminile path trace**: ambient pe emisferă (cer deasupra, sol dedesubt — nu mai e gri plat), penumbră moale (0.35 în loc de negru total) și intensitatea din Lighting (Sun power).
- **Video mai rapid la rezoluții mari**: la 4K se dezactivează automat supersampling-ul (ar fi randat la 7680×4320) și checkbox-ul explică costul.
- **Fontul și înălțimea textului, din Settings**: alegi **Inter**, **Lato** (nou, inclus, SIL OFL), fontul implicit egui sau **orice font din Windows** (listă cu filtrare); plus **înălțimea textului 10–26 px**. Se aplică imediat, fără repornire.
- **Tăietura din cubul de secțiune**: planul evidențiat în 3D ȘI exportul DWG/PDF folosesc aceeași înălțime, reglabilă în panoul Sections („Cut height in box"). Când tragi fețele Z ale cubului, secțiunea se mută odată cu el.
- **Path trace pe toate nucleele**: pixelii unui sample sunt împărțiți prin `rayon` — de ~6–8× mai rapid pe procesoarele obișnuite (era un singur fir de execuție).
- **Export BCF 3.0**: în Settings › Export alegi 2.1 sau 3.0; la 3.0 comentariile stau în interiorul `<Topic>`, conform specificației (BIMcollab / Solibri noi).
- **Export COBie 2.4**: buton nou în tabul Export („COBie…") — registru xlsx cu Contact, Facility, Floor, Type, Component, System, pentru predarea către facility management.
- **Installer mai prietenos**: pagina de bun venit are carduri colorate cu recomandările aplicației (Clash, review federat, scripturi, path trace) și pagina de final are „Getting started"; fereastra e mai mare și defilabilă. Rămâne **per-utilizator, fără drepturi de administrator**.
- **Verificări**: 156 de teste trec, `cargo check` curat pe aplicație și pe installer.

## 0.27.1 - 2026-11-22
- **Motor Rhai activat**: scripturile `.rhai` din consola Script chiar se executa. API expus: `select_where`, `select_ids`, `selected_count`, `find_where_empty`, `set_prop`, `create_clash_test`, `zoom_to_selection`, `export_bcf`, `export_excel`, `log`. Butoanele **▶ Run** / **Run all** sunt functionale; actiunile se aplica in ordinea inregistrata (selectie, proprietati, teste clash, zoom). 3 teste unitare noi.
- **Fix path trace**: bucla de repaint nu mai continua dupa terminare (aplicatia nu mai „merge" continuu); preview-ul foloseste acum acelasi spatiu de coordonate ca rendererul (nu doar cer); ETA + anunt de finalizare; textele EN/RO.
- **Planuri de taiere opuse**: Front/Back si Left/Right dau acum planuri DIFERITE (distanta fata de latura aleasa, 25% implicit); la fel Top/Bottom.
- **Highlight doar in Section Box**: planul portocaliu de taiere apare doar cand sectiunea e in modul **Box**, nu permanent in vizualizare.
- **Fix overlay DWG**: buton **🎯** in fereastra de overlay pentru zoom la desen (daca nu se vede la cota curenta).
- **Fix clipire UI size**: schimbarea font/UI size se aplica la eliberarea sliderului, nu la fiecare pas de tractiune.
- **Roadmap 0.28 notat** in `docs/ROADMAP_0.28.md` (BIM complet + functionalitati + performanta, fara instancing).
- **Mărimea interfeței / fonturi (DPI)**: setare nouă în **View › Options › Interface size** (75%–200%, pas de 5%), salvată în `settings.json` și aplicată întregii interfețe prin `egui::Context::set_zoom_factor` — texte, tabele, panouri și ferestre se scalează împreună. O valoare invalidă dintr-un `settings.json` stricat revine la 100%.
- **Panouri și ferestre mai vizibile**: contur subtil de 1 px, specific fiecărei teme (`theme::border()`), aplicat panourilor dockuite și tuturor ferestrelor plutitoare — ies în evidență fără să pară grele.
- **Coloane trăsăbile (stretch) în tabele**: componenta comună `src/ui/table.rs` folosește `TableBuilder::resizable(true)` + `Column::initial` în loc de `Column::exact` (care bloca lățimea). Aplicată în tabelul de teste Clash Detective și în TimeLiner; tabelul de rezultate Clash avea deja suport.
- **Redenumire cu mouse-ul**: clic dreapta › **✏ Rename** pe un rând din Clash Detective sau TimeLiner → caseta de nume primește focus automat; Enter / clic în afară confirmă. Crearea rămâne prin **➕ Add Test**, respectiv **➕ Task**.
- **Fereastră Settings dedicată**: butonul **⚙ Settings** din ribbon (și File › Settings, sau Ctrl+K „settings") deschide o fereastră cu toate setările aplicației: aspect (temă, mărime interfață / fonturi, limbă), export DWG, navigare, fișiere și Live Link. Controlul de mărime e preluat și în tabul View.
- **Meniu Script**: tab nou în ribbon cu **Console / New Script / Folder / API Help**. Consola listează fișierele `.rhai` din `%APPDATA%\ManageBIM\Scripts`, creează șabloane și copiază calea dosarului. Motorul de execuție Rhai urmează în 0.28.
- **Secțiuni DWG / DXF / PDF din Front / Back / Left / Right**: în Settings › Export alege direcția și poziția exactă a planului de tăiere (0–100% din bounding box); funcționează și fără secțiune activă. Anotațiile (hatch, etichete, axe, niveluri) se pot dezactiva; pentru Back / Right axa se inversează ca în vederea corespunzătoare. Butonul **Cut to PDF** scrie aceeași tăietură ca desen vectorial pe o plansă A3–A0, cu cartuș, la poziția exactă a anotatiilor din DWG.
- **Fix path trace**: butonul ▶ Start nu mai pornea după o randare terminată (job-ul rămânea în memorie și era considerat „running"); acum pornește o randare nouă, iar firul UI nu se mai blochează la rezolutii mari (`try_lock`). Feedback nou: „Preparing scene / first sample".
- **Fix suprapunere ribbon**: bara cu search / Model focus / temă / Setări / numele proiectului a fost mutată într-un **panel separat deasupra ribbonului**; taburile au acum toată lățimea și nu se mai suprapun.
- **Meniu Cut View** în Sections: alegi **Current / Front / Back / Left / Right / Top / Bottom**, cu **evidențiere vizuală** a planului de tăiere în model (suprafață portocalie translucidă + contur); poziția e reglabilă 0–100%.
- **Import DWG la poziția tăieturii**: fișierul exportat prin „Cut to DWG" conține metadatele planului (comentariu DXF + sidecar `.mbplane`); la import, desenul 2D este repus automat în planul 3D exact din care a fost extras (cu origin și oglindire corecte).
- **Foldere Viewpoints**: redenumirea se confirmă și la click în afară (nu doar Enter); rădăcina „No folder" are meniu (folder nou, redenumire etichetă), iar eticheta e configurabilă în Settings.
- **Scripturi**: folderul cu `.rhai` e configurabil în Settings; consola are buton **Install examples**, iar în `examples/scripts/` sunt 3 scripturi exemplu (selectare, marcare date lipsă, set de teste clash).
- **Path trace complet**: ETA (timp rămas) în progress bar, anunț clar la finalizare, text EN/RO și corectarea spațiului de coordonate (geometria era translată cu `origin` pe când camera era locală → imaginea arăta doar cerul).
- **Instalator 0.27.1 complet**: include runtime-ul OpenCascade (STEP / IGES / BREP / FCStd) și DLL-urile add-in-urilor Revit 2023–2026, AutoCAD R24/R25 și Navisworks 2022–2026.
- **Documentație**: textul învechit care anunța instalatorul 0.25.5 a fost eliminat din README.
- **Verificări**: 148 de teste trec (28 unitare + 120 integrare), 0 eșuate; `cargo check --all-targets` fără erori.

## 0.27.0 - 2026-11-21
- **Build-ul add-in-urilor reparat**: `cargo build --release --features addins` functionează din nou. Cele trei instalere (`ManageBIM-Revit-AddIn.exe`, `ManageBIM-AutoCAD-AddIn.exe`, `ManageBIM-Navisworks-AddIn.exe`) au sursele în `src/bin/addin/` și includ automat DLL-urile din `installers\payload\`; dacă lipseau DLL-urile, primesți un mesaj clar cu scriptul C# de rulat. Logica de instalare e în `src/addin_install.rs`, cu 5 teste noi (Revit 2023–2027, 2027 folosește DLL-ul de 2026, AutoCAD R24/R25, Navisworks vechi/nou, dezinstalare).
- **Monoliții sparți în module**: `ui.rs` (10.311 → ~4.600 linii) și `app.rs` (8.811 → ~2.700 linii) au acum 7, respectiv 16 submodule (`src/ui/`, `src/app/`): coordination, tree_props, time, tools, analysis, clash, grids, project, anim, materials etc. Nicio funcționalitate mutată — doar organizare.
- **Interfață mai prietenoasă**: pagina de start are logo isometric, buton Open evidențiat, carduri „Welcome” cu acțiuni rapide (Open / Demo / Commands) și sublinierea tab-ului activ în ribbon.
- **Corecții**: pachet E57 trunchiat → eroare clară în loc de panic; sincronizarea issue-urilor partajate folosește fișiere temporare unice per proces (fără coliziuni între colegi); GUID-urile invalide din folderul comun sunt ignorate; fișierul `.json.tmp` rămas e curățat; backtrace-ul din `crash.log` păstrează simbolurile (`strip = "debuginfo"`); remove duplicate branches în UI și importul nefolosit.
- **Clash Detective spacios**: buton **⛶ Focus** în panoul de jos (și în meniul contextual) deschide Clash Detective într-o fereastră aproape cât ecranul; Esc sau „Exit focus” revine la model. Panoul de jos are și buton **⤢** de maximizare, iar varianta plutitoare pornește la 1100×760.
- **Fonturi mai vizibile**: Inter cu mărimi mărite (Small 11, Body/Button 14, Heading 19, Mono 13) și ținte de click mai mari.
- **OpenCascade inclus**: scriptul `tools\build-occt.ps1` găsește CMake / Ninja instalați per-user (winget) și compilează toolkit-urile necesare; STEP / IGES / BREP native funcționează.
- **DLL-uri add-in construite**: Revit 2023–2026, AutoCAD R24/R25, Navisworks 2022–2026; scripturile C# folosesc și compilatorul Roslyn din .NET SDK-ul per-user (cu referință `mscorlib` pentru .NET Framework).
- **Test Navisworks clash lifecycle**: verificat New → Active → Resolved → New și păstrarea statusului Approved la re-rulare (ca în documentația Autodesk).
- **Clash Detective — paritate Navisworks**: Auto-group după Model A/B, Assigned To și Status; **Filter by Selection** (None / Inclusive / Exclusive); statusul **Approved / Resolved** salvează cine și când (`approved_by/at`, `resolved_by/at`, cu tooltip în tabel); **⇄ SwitchBack** trimite clash-ul în Revit / Navisworks ca viewpoint cu selecția celor două elemente.
- **Scan vs Model**: diferențele as-built (Missing / Partial) pot deveni test de clash cu norul de puncte; coloana „Item B” arată „Point cloud (scan)”.
- **4D**: opțiunea „Show only scheduled elements” ascunde tot ce nu e legat de o sarcină — vezi doar ce se construiește.
- **Visual style „Hidden line”**: suprafețe neutre, muchii ascunse de geometrie (ca în AutoCAD / Navisworks).
- **Ferestre plutitoare**: buton **⤢ Stretch to screen** / **⤡ Restore size**; redimensionare liberă pe margini și colțuri.
- **Persistență UI**: filtrul, tabul, gruparea, modul de afișare, auto-zoomul și setarea 4D se salvează în `settings.json`.
- **Properties mai dens**: carduri cu padding redus, valori pe o linie cu tooltip complet, antet compact — încap mult mai multe informații.
- **Tema Nord mai inchisa** cu acelasi contrast al textului, apropiata de aspectul din captura ta.
- **Path tracing progresiv (CPU)**: buton „Path trace image…” în Render, cu rezoluție, samples, limită de timp, anulare și export PNG.
- **Cut to DWG**: anotațiile se plasează doar deasupra elementelor tăiate, cu gap, fără ce e dedesubt.
- **Visual style „Hidden line”** adăugat și în ribbon (Visual Style).
- **Teste**: 148 de teste trec (28 unitare + 120 integrare), 0 eșuate.

## 0.25.5 - 2026-11-21
- **Clash Detective ca în Navisworks**: lista testelor cu coloanele Name, Status (New / Done / Old), Clashes, New, Active, Reviewed, Approved, Resolved; butoanele **Add Test, Reset All, Compact All, Delete All, Update All**; tab-urile **Rules / Select / Results / Report**; meniu contextual pe test (Run, Reset, Compact, Duplicate, Delete).
- **Update All**: rulează toate testele și arată sumarul: ce e nou, ce e încă activ, ce s-a rezolvat, pe fiecare test, cu diferența față de rularea anterioară.
- **Import / Export Clash Tests**: XML compatibil Navisworks (Clash Detective › Import / Export), cu seturile de selecție folosite (Model / Type / Discipline devin search sets); CSV / Excel, un rând pe test, de editat și reimportat. Testele cu același nume se actualizează, rezultatele rămân.
- **Clash Matrix pe teste**: Selection A pe rânduri, Selection B pe coloane, în fiecare celulă testele perechii cu stările lor (Open, Total, New, Active, Reviewed, Approved, Resolved); click pe celulă deschide testul. Excel: foaia Matrix, câte o foaie pe stare și lista testelor. **Matricea de seturi**: bifezi perechile și se creează testele.
- **Date pe obiecte ca în Navisworks**: în Properties, butonul **Custom** › Add / Delete / Rename User Data Tab și Insert New Property; proprietățile și valorile se editează direct în tabel și se scriu pe toate elementele selectate (și pe geometrie fără date: STEP, DWG, OBJ). Se salvează în proiect și apar în Find, Profiler, Model Checker și exportul IFC.
- **Import proprietăți din Excel / CSV**: alegi coloana cheie și după ce se potrivește (GlobalId, Name sau orice proprietate); fiecare altă coloană devine o proprietate. **Export Properties** face șablonul Excel (un rând pe element, cu cheia) de completat și reimportat.
- Grupul **Data** din ribbon: Add Property, Import Properties, Export Properties, Sets ⏷ și Schedule ⏷ (meniuri în locul butoanelor duble).
- **Draw Path reparat**: traseul nu mai urcă metri deasupra podelei între puncte la înălțimi diferite (curba e lină doar în plan).
- Bara din vederea 3D are lățime fixă: butoanele nu se mai mută sub mouse când treci în Walk; Path și Play sunt mereu pe bară.
- **Fereastră separată Animations** (Render › Animations), despărțită de Render / Materials: lista animațiilor cu **▶ Play pe fiecare** (Record, Orbit 360°, Viewpoints, Walk path, 4D), playerul (început, keyframe anterior, înapoi, pauză, stop, play, keyframe următor, sfârșit, bara de timp, Loop, Ping-pong) și **Export video** cu rezumatul a ce se exportă. Editarea keyframe-urilor și animația obiectelor (culoare, transparență, vizibilitate) sunt ascunse sub „Edit keyframes (advanced)”.
- **Import 4D**: secvența de construcție din TimeLiner devine animație (~1 s pe săptămână de șantier, din vederea curentă); fără planificare, întâi se alege fișierul (CSV, MS Project XML, Primavera P6 XML).
- **4D reparat**: sarcinile TimeLiner importate înainte ca modelele să se încarce (ex. proiectul demo) se leagă acum automat de elemente - simularea 4D arată din nou construcția.
- **Record**: înregistrează navigarea în timp real ca animație nouă.
- **Render with materials**: videoclipul se exportă în stilul Realistic (materiale, texturi, reflexii, umbre), iar vederea revine apoi la stilul tău.
- Render: tab-ul Image (setări și Render Image) + Materials.
- Sursa **bimc-convert** (`src/bin/bimc_convert.rs`) e acum în proiect: proiectul se compilează pe orice calculator și pe GitHub Actions.

## 0.24.0 - 2026-11-20
- **Compare pe parametri**: lista parametrilor schimbați între două versiuni ale modelului, cu numărul de elemente; click pe un parametru = selectează elementele și arată valoarea veche → nouă. Raport CSV (GUID, element, tip, parametru, vechi, nou).
- **Verificări rapide fără IDS** (Model Checker › ⚡ Quick checks): elemente fără nivel, fără nume, fără clasificare, fără material, fără geometrie, geometrie degenerată, duplicate (același tip și aceeași geometrie în același loc), GUID dublat. Select pe fiecare verificare și raport CSV.
- **Colorare după parametru cu legendă**: legenda Appearance Profiler apare în vederea 3D și se desenează pe imaginile și videoclipurile exportate.
- **Umbre după poziția soarelui**: umbre aruncate (shadow map, margini moi) în vedere, imagini și video; soarele după dată, oră, latitudine / longitudine, fus orar și nordul proiectului (Lighting › „From date, time and location”), cu scurtături pentru 21 martie / iunie / decembrie.
- **Import planificare din MS Project (XML) și Primavera P6 (XML)**, pe lângă CSV. Legarea de elemente: `[Level=Level 1;Type=IfcSlab]` la sfârșitul numelui activității (sau câmpul Text1 în MS Project); activitățile sumar se sar.
- **Video 4D cu dată și legendă**: pe fiecare cadru apare data simulării, progresul și activitățile în lucru, colorate ca în simulare (Render › „4D date & legend”).
- **Clash pe niveluri de gravitate**: Critical / Major / Minor după pătrundere (praguri pe test) sau distanță (clearance), afișate în listă și în rapoartele HTML / CSV. **Șabloane de teste** (📋): Structură vs HVAC / Instalații / Electrice, Arhitectură vs HVAC, distanțe minime între instalații, duplicate. Selecție nouă „Discipline” (Structure, Architecture, MEP...) recunoscută automat.
- **Parametri adăugați pe elemente** (Properties › „Add parameter”): pentru elemente fără date (DWG, OBJ, STEP...) sau informații de coordonare; se salvează în proiect, apar în Find, Profiler, Model Checker și exportul IFC (grupul „User”).
- **Test pe scene mari**: 382 500 elemente / 5,9 milioane triunghiuri — construire 0,2 s, clash 0,05 s, verificări rapide 1 s, ~24 FPS cu umbre; la scene de peste 2 milioane de triunghiuri umbrele se opresc cât timp camera se mișcă.

## 0.23.0 - 2026-11-20
- **Planuri 2D complete din secțiuni** (Cut to DWG / Cut on Sheet): hașură ANSI31 pe pereți, stâlpi, plăci, grinzi tăiate; etichete (numărul ușilor și ferestrelor, tipul pereților) fără suprapuneri; axe cu bule și lanțuri de cote între axe plus cota totală; pe secțiuni verticale: liniile de nivel cu cotă și axele tăiate. Mărimile textelor sunt în mm de hârtie, după scara planșei. Se poate opri din Title Block („Complete 2D drawing”).
- **Interfața în limba română** (EN / RO): View › Language, meniul File sau Ctrl+K „Language”. Se traduc filele, grupele și butoanele ribbon-ului, tooltip-urile frecvente, titlurile panourilor și meniul File; alegerea se salvează.
- **Stilul Realistic fotorealist**: reflexii ale cerului cu Fresnel, sticlă care reflectă la unghiuri razante, tone mapping filmic (ACES), materiale atribuite automat după tipul IFC când nu există atribuiri.
- Path tracing (randare fotorealistă statică) mutat în versiunea următoare.

## 0.22.0 - 2026-11-20

- **IFC mai bun**: golurile (usi, ferestre, treceri - IfcRelVoidsElement) sunt **taiate din pereti si placi**; **sistemele / zonele** (IfcSystem, IfcZone) ca proprietati "Systems"; **clasificarile** (Uniclass, OmniClass... - IfcClassificationReference) in grupul "Classification"; **georeferentierea** (IfcMapConversion: E, N, H, rotatie, CRS) in informatiile modelului.
- **Model Checker**: **export IDS 1.0** (buildingSMART) - dus-intors exact cu importul; cerinta noua "unique" (valori duplicate: Mark, GUID...).
- **Clash inteligent**: conexiunile normale (perete-placa, grinda-stalp, teava-suport, izolatie...) ignorate pana la o patrundere aleasa; **responsabil automat** dupa disciplina (structura > arhitectura > HVAC > sanitare > electrice); **grupare pe sistem**.
- **Foldere pentru viewpoints / markup-uri**: tragi viewpoint-urile in foldere (si subfoldere), redenumesti, exporti doar un folder (BCF, PDF, Excel, HTML, Navisworks XML); folderele trec in Navisworks (XML si add-in-ul Issues).
- **Undo / Redo al vizualizarii** (Ctrl+Z / Ctrl+Y, butoane in bara de jos): selectie, elemente ascunse, sectiune, camera.
- **Suprapunere DWG / DXF 2D** peste model (Sections › DWG Overlay): linii, polilinii, arce, cercuri, blocuri; la cota unui nivel, cu deplasare, rotatie, culoare; salvata in proiect.
- **Versiunile Autodesk**: NWD / NWC / RVT se deschid cu versiunea Navisworks suportata (2026 -> 2022), cu trecere automata la urmatoarea daca una esueaza si alegerea versiunii in setari; add-in-urile se instaleaza doar in versiunile suportate (Revit 2023-2026, AutoCAD / Plant 3D 2024-2026).
- **Stabilitate**: proiectul si setarile se salveaza sigur (fisier temporar + copie .bak, recuperare automata din .bak); blocarile interne nu mai pot opri aplicatia in bucla dupa o eroare.
- Manerele section box-ului mai mari si prinse pe toata sageata; chenarul de randare debifat implicit (Render › Show frame).
- **Verificare generala automata**: proiectul demo trece prin toate functiile principale (selectie, Undo, clash, Model Checker, IDS, foldere, exporturi IFC / web / DWG, salvare si redeschidere).

## 0.21.0 - 2026-11-20

- **Linux si FreeBSD**: aplicatia compileaza pentru Linux (x86-64, X11 / Wayland) si FreeBSD; folderele de date dupa standardul XDG (`~/.config/ManageBIM`, `~/.local/share/ManageBIM`), dialoguri de fisiere prin xdg-desktop-portal (cu camp text ca rezerva), deschiderea fisierelor cu `xdg-open`. Pachete: **AppImage** (Linux, un singur fisier, fara root) si arhiva `.tar.gz` (FreeBSD). Add-in-urile si cititorul STEP nativ raman doar pe Windows.
- **GitHub Actions**: la fiecare push se compileaza si se testeaza pe Windows, Linux si FreeBSD; un tag `v*` publica pachetele in Releases.
- Programele de instalare a add-in-urilor se construiesc doar cu `--features addins` (scriptul de Setup), ca proiectul sa compileze dintr-un clone curat.
- **Export DWG verificat**: recitit si comparat cu sursa (layere, linii, texte, unitati, coordonate). Corectat: layerul textelor din cartus (`SHEET_TEXT`) nu era definit.
- Pagina de start cu iconite vectoriale; **README** nou, cu capturi actuale.

## 0.20.1 - 2026-11-20

- **DWG fara ODA File Converter**: exportul DWG (taietura sectiunii, planse, axe) foloseste scriitorul DWG integrat (format AutoCAD 2018); fisierul scris e recitit ca verificare. ODA ramane doar ca rezerva; DXF-ul intermediar se sterge.

## 0.20.0 - 2026-11-20

- **Paleta de comenzi Ctrl+K** (si campul „Search or Ctrl+K” din dreapta sus): peste 70 de comenzi cu cautare aproximativa (si cuvinte in romana: „sectiune”, „planse”, „cartus”...), navigare cu sagetile + Enter; scrii numele unui element si il selecteaza cu zoom.
- **Stiluri de afisare** (View / Render › Visual Style si Ctrl+K): **Realistic** (materiale, texturi), **Shaded** (culorile din fisier), **Concept** (macheta alba, mata, margini accentuate), **Wireframe**; stilul ramane salvat.
- **Cut to DWG**: implicit **2D in Model space** la coordonatele reale; nou **Cut on Sheet** - pe plansa **A3 / A2 / A1 / A0**, la scara automata sau fixa (1:20 - 1:5000), cu chenar si cartus.
- **Editorul de cartus** (Sections / Viewpoint › Title Block): firma, proiect, beneficiar, desenat, verificat, prefixul numarului de plansa, revizie, note, formatul foii si scara - salvat in proiect, folosit de plansele PDF si de DWG. Plansele PDF respecta formatul ales.
- **Manual integrat** (Help › Manual): 14 capitole cu cautare. **Proiect demo** (Help › Demo, si pe pagina de start): Block A cu arhitectura + structura, instalatii si planificarea 4D.
- **Model Checker**: cerinta noua **„unique”** - valoarea trebuie sa fie unica (Mark, numar de usa, GlobalId); duplicatele apar ca erori.
- **Viewer web**: **sectiune pe inaltime** (glisor) si **masurare** intre doua puncte (tastele C si M).
- Verificare completa a codului (clippy: corectitudine, cod suspect, performanta) si corecturi; cautarea din paleta e memorata; Find Items fara butoane dublate; iconita vectoriala pentru bara de navigare.

## 0.19.0 - 2026-11-20

- **Interfata**: font **Inter** (OFL) si **iconite vectoriale Phosphor** (MIT) in locul emoji-urilor - ribbon, bara de navigare, titlurile panourilor.
  - **Panourile de jos in bara de stare**: filele (Find, Clash, TimeLiner, Viewpoints...) stau jos in bara de stare; clic = panoul se ridica (cu animatie), clic pe fila deschisa = coboara. Butoanele din ribbon il ridica automat.
  - **Arborele**: punct colorat pe categorie / culoarea elementului, numarul elementelor intr-o insigna, randul selectat cu nuanta de accent si bara de 2 px.
  - **Find Items cu chip-uri**: `IFC Type = Wall ×`, `+ Condition`, `Find All`, si „N conditions · M elements in scope”.
  - Animatii: hover cu fade in ribbon si arbore, tranzitie la schimbarea tab-ului.
  - Imaginea 3D: **margini fine** pe elemente (Render › Edges), umbre de contact mai moi, fundal cu „orizont” luminos.
- **Live Link - selectie sincronizata** cu **Revit** (ManageBIM › Sync Selection) si **Navisworks** (Tool Add-ins › Sync Selection), in ambele sensuri; in ManageBIM: Select › Live Link. Potrivire dupa UniqueId / IfcGUID / GlobalId; zoom optional pe selectia primita; starea in bara de jos.
- **As-built check** (Analyze › Scan vs Model): modelul fata de norul de puncte E57 / LAS - construit / partial / lipsa / nescanat, cu toleranta si praguri, culori pe model, Select / Isolate, raport Excel.
- **Planse PDF** din viewpoints (Viewpoint › PDF Sheets): A3 landscape, imaginea mare, descriere si comentarii, cartus (proiect, viewpoint, stare, responsabil, data, numar plansa).
- **Taietura sectiunii in DWG / DXF** (Sections › Cut to DWG): sectiunea pe nivel = plan la +1.20 m, planul de sectiune = sectiune / fatada; un layer pe tip de element.
- **LOD adaptiv**: in miscare, pe modele mari, obiectele mici se ascund temporar dupa FPS (pana la 24 px) si revin cand camera se opreste.

## 0.18.0 - 2026-11-19

- **Interfata noua (redesign)**: ribbon pe **carduri fara chenare** (adancimea vine din suprafete, nu din linii), **11 tab-uri**: Home, Select, Viewpoint, Review, Sections, Coordination, Analyze, Render, Export, Share, View.
  - Trei trepte ale ribbon-ului, din sageata din dreapta sus: **Full** (iconite + etichete), **Compact** (doar iconite, numele in tooltip), **Mini** (doar tab-urile); preferinta ramane salvata. Dublu-clic pe un tab = Mini / inapoi.
  - Toate temele: hover fara contur, selectie ca nuanta de accent, separatoare abia vizibile, ferestre plutitoare doar cu umbra; rotunjimile temelor functioneaza (erau fixate la 3.5).
  - Panourile laterale au filele ca un control segmentat (Tree / Prop Tree / Sets), fara linii.
- **Select Same Type** (Ctrl+Shift+A, clic dreapta, Home › Same Type, Select › Select Similar): toate elementele vizibile cu acelasi tip (Revit Family and Type / IFC type), din toate modelele; si **Select Same Category**.
- **Export Web viewer** (Share › Web viewer): un singur fisier .html cu modelul (sau selectia) - vizualizare 3D WebGL, arbore model › tip, cautare, proprietati, ascundere / izolare, X-ray. Se deschide in orice browser, fara internet si fara instalare.
- **Biblioteca de materiale**: import de pachete PBR (.zip de pe freepbr.com, ambientCG, Poly Haven... sau folder dezarhivat) - imaginile se copiaza in `%APPDATA%\ManageBIM\Materials`, harta de culoare devine textura, rugozitatea da luciul, metallic da metalicitatea. Materialele raman disponibile in orice proiect; „Save selected material to my library” pentru materialele proprii.
- Corectat: in vederea **ortho**, orbitarea nu mai sare cu zoom-ul departe.

## 0.17.0 - 2026-11-19

- **Model Checker** (Coordination › ✔ Checker): verificarea datelor modelului dupa reguli.
  - Regula = „Applies to” (tip IFC / categorie, proprietati, atribute) + „Requirements” (proprietate prezenta, valoare exacta sau din lista, model /regex/, interval numeric 10..20, optional / interzis).
  - **Import buildingSMART IDS 1.0** (.ids): entity, attribute, property, classification, material; conditiile nesuportate (ex. partOf) sunt raportate.
  - Reguli de pornire (⭐), editor de reguli, salvare / incarcare .mbrules; regulile se salveaza si in proiect.
  - Rezultate pe regula (trec / nu trec / neaplicabile), lista elementelor gresite cu motivul; Select / Isolate / Focus.
  - Export **Excel** (Summary + Failures) si **BCF** (un issue pe regula, cu elementele selectate si camera pe ele).

## 0.16.0 - 2026-11-19
- **Aspect „studio”** (pentru toate temele) + tema nouă **Studio** (aproape negru, albastru electric):
  bara de unelte de jos, compactă, pe grupe (Select, Window, Hide, Isolate, Unhide, Focus, Orbit, Pan, Walk, Fit, Home,
  Measure, Section, Markup), **Properties pe carduri** cu filtru și butonul **Show in Model**, **căutare în model** și
  punct colorat pe fiecare model în arbore, **nivelul curent în bara de stare** (alegerea lui face secțiunea pe nivel).
- **Matricea de clash** (Clash Detective › ▦ Matrix): deschise / total pe fiecare pereche de modele, toate testele,
  export Excel.

## 0.15.1 - 2026-11-19
- **Plant 3D / AutoCAD**: comenzile de referință apar acum (înainte nu erau înregistrate) și au butoane în tab-ul
  ManageBIM › Reference: **Attach / Reload / Detach Reference**.
- **Revit Reference** compact și rapid: o plasă netedă pe culoare (fără muchiile triunghiurilor, fără grup), fixată (pin);
  Load / Reload / Unload ca înainte.
- Bara de navigare: **Select, Window, Hide, Hide Unselected, Unhide All**.
- **Section box ca în Revit**: săgeți pe fiecare față - tragi de ele și fața se mută; **Model box** (Viewpoint › Sectioning)
  pune cutia în jurul întregului model, **Fit Section** în jurul elementelor selectate.
- Bara de panouri de jos se trage liber în sus / în jos (mâner vizibil); font mai mare în ribbon și pe filele panourilor.

## 0.15.0 - 2026-11-19
- **Panouri profesionale**: fiecare zonă (stânga / dreapta / jos) are 📌 **auto-hide** - devine o bandă subțire cu
  file, panoul apare peste model când îl atingi și se ascunde singur; **View › Auto-hide** pentru toate, **Hide panels
  (F11)** pentru tot ecranul pe model.
- **Selecție cu fereastră** (Home › Window): stânga → dreapta = complet în interior, dreapta → stânga = atinge
  (ca AutoCAD), Ctrl adaugă.
- **Export IFC doar pentru selecție** (Output › IFC › Selection, sau click dreapta › Export selection to IFC).
- **Export IFC mai corect**: vârfuri sudate (0.1 mm), solide închise marcate Closed, o suprafață pe culoare,
  plasarea fiecărui element la colțul lui (precizie), geometria identică scrisă o dată (IfcMappedItem).
- **Relocare ca în Navisworks** (Review › Relocate): **Move** punct → punct, **Rotate** (pivot + direcții),
  **Align** fața unui model pe o fată țintă; pentru tot modelul sau doar mutarea selecției.
- **Secțiuni pe niveluri mai bune**: grup **Level** în Viewpoint (nivel, ▲ ▼, box, plan, doar nivelul), **PgUp / PgDn**,
  margini reglabile (placa de sub nivel / de deasupra), **Only this level** (ascunde restul).
- **Import axe din DWG / DXF** (Edit Grids): liniile stratului de axe + etichetele din bule; stratul se ghicește sau se alege.
- **Referință în Revit și AutoCAD / Plant 3D** (Output › Reference → .mbref):
  Revit - butonul **ManageBIM Reference** (Load / Reload / Unload, DirectShape Generic Models în grup fixat);
  AutoCAD / Plant 3D - **MBREFERENCE / MBREFRELOAD / MBREFUNLOAD** (plase 3D pe strat blocat).
- Stabilitate: exporturile / importurile din dialoguri rulează protejat (o eroare internă nu mai închide aplicația);
  DWG-urile cu solide ACIS se încarcă ~15% mai repede.

## 0.14.0 - 2026-11-19
- **.bimd** - echivalentul NWD: **Publish** (Home › Project, sau File) pune proiectul și toate modelele într-un singur
  fișier, care se deschide pe orice PC fără fișierele sursă; Save scrie din nou în .bimd. Se asociază cu ManageBIM.
- **Pagina de start ca în Navisworks**: Open… cu meniu (model / proiect), New, Recent ca **carduri sau listă**,
  **Sort by** (ultima deschidere, nume, dată, tip), **Search**; butonul **Start** o arată peste proiectul deschis, iar
  săgeata ⬅ (sau Esc) te întoarce la proiect. Când deschizi altceva, întreabă dacă salvezi.
- **New** intră direct într-un proiect gol, cu toată interfața și Save.
## 0.13.1 - 2026-11-19
- **New** (pagina de start și File) face un proiect nou gol, cu toată interfața și Save (Ctrl+S).
- **Secțiune pe niveluri** (Sectioning › By level): **Level box** (de la nivel la nivelul următor, ◀ ▶ între niveluri) sau
  **Plan cut** la o înălțime peste nivel; planul de secțiune se vede ca o **suprafață verde transparentă** (Show plane).
- **Axe create în ManageBIM** (View › Edit Grids): generator (număr de axe, distanțe, etichete 1,2,3 / A,B,C, rotație),
  **origine și direcție alese cu clic în model** (snap pe colțuri), mutare / rotire, editare axă cu axă, preluare din modele.
- Axele arată ca pe planșă: **linie de ax, bulă albă cu etichetă** în prelungirea liniei; mărimea bulelor și
  **prelungirea liniilor** reglabile - se văd și de la distanță.
- **Export axe DXF** (straturile GRID / GRID_TAGS, coordonate reale în metri) și **DWG** prin ODA File Converter, dacă e instalat.
## 0.13.0 - 2026-11-19
- **Axe și niveluri** (View › Grids & Levels): axele din IFC (IfcGrid) cu bulele etichetelor, desenate pe nivelul de sub
  cameră, și nivelurile cu nume și cotă; **Grids** și **Levels** se ascund separat.
- **Niveluri proprii** (View › Edit Levels): ±0.00 al proiectului, nume și cote editabile, preluate din modele cu un clic;
  salvate în proiect.
- **Locația clash-urilor** „C-4 / Level 2” în Clash Detective, în rapoartele HTML / CSV și ca grupare automată
  (Group by › Grid location).
- **Măsurători cu snap** pe colț, mijloc de muchie și muchie (simbol pătrat / triunghi / X); cotele se salvează în viewpoint.
- **Umbrire de contact (SSAO)** pentru adâncime (View › Lighting › Contact shadows) și **tăieturi pline** hașurate la
  secțiune (Sectioning › Filled cuts). Se aplică și imaginilor / video-urilor.
- **Nori de puncte LAS** (necomprimat, formatele 0-10); LAZ: mesaj cu conversia în LAS.
- **Salvare automată** a proiectului la 3 minute (în %LOCALAPPDATA%\ManageBIM\Autosave, fișierul tău nu e atins) și
  **recuperare** pe pagina de start după o închidere neașteptată.
- **Issue-uri partajate** (Review › Shared Issues): un folder comun (rețea, SharePoint / OneDrive sincronizat), un fișier
  pe issue, sincronizare automată, ștergeri propagate, conflictele păstrate ca „(my copy)”.
- Revit: textul markup-urilor cu un tip de text propriu „ManageBIM Markup …” - mare, bold, în culoarea markup-ului.
## 0.12.1 - 2026-11-18
- **Pagina de start** (ca Navisworks): la pornire doar ribbon-ul (inactiv) și ecranul cu **Open / Open Project / New** și
  fișierele **recente** ca niște carduri (tip, nume, data); click deschide, click dreapta: Show in folder / Remove from list.
  Panourile apar după ce se deschide un model sau un proiect.
- Tema **Tokyo Night** (View › Theme, sau butonul de temă din dreapta sus).
- **ViewCube mai mic** și interfață mai compactă (spații, butoane și panouri implicite mai înguste) - mai mult loc pentru model.
## 0.12.0 - 2026-11-18
- **Nori de puncte E57** (fără programe externe): fiecare scanare e un element în arbore (ascunde / izolează / section box),
  culori RGB sau intensitate. **View › Scene › ☁ Point Cloud**: densitatea (1-100 %) și mărimea punctelor; în mișcare se
  desenează automat mai puține puncte.
- **Export IFC4** (Output › IFC › Export IFC): selecția sau tot ce e vizibil, cu geometria, culorile, nivelurile,
  GUID-urile originale și **toate proprietățile** (un Property Set pe grup).
- **Lumina** (View › Scene › 💡 Lighting): luminozitate, lumină ambientală, intensitatea și poziția soarelui -
  se aplică și imaginilor / video-urilor (AVI cu materiale), salvată în proiect.
- **Materiale și profil de culori în Excel / CSV**: export, editare în Excel, import înapoi (pe lângă .bimmat / .bimprofile).
- **Scoate un model din proiect**: click dreapta pe model în Selection Tree › Remove model from project (fișierul rămâne pe disc).
- **Markup-uri în Revit și Navisworks** prin „ManageBIM Issues”: liniile, săgețile, dreptunghiurile, norii și textele
  apar în vederea creată (Revit: Model Lines colorate în grupul „ManageBIM markup”, texte în vederea 3D blocată;
  Navisworks: redlines pe Saved Viewpoint).
- **Installer grafic**: Bun venit › Componente (alegi add-in-urile Revit / AutoCAD-Plant 3D / Navisworks și scurtătura) ›
  Instalare cu progres › Finish. Arată când e o actualizare (versiunea veche › nouă). `/S` rămâne instalare fără întrebări.
## 0.11.0 - 2026-11-18
- **Import BCF** (2.1 / 3.0): topic-urile devin viewpoints cu cameră, status, prioritate, comentarii și elementele selectate (după GUID).
- **Clash-uri spre alte aplicații**: export BCF (Revit, ACC, Solibri, BIMcollab) și viewpoints Navisworks cu section box în jurul fiecărui clash.
- **ManageBIM Issues** în Revit și Navisworks: issue-urile / viewpoints din ManageBIM se partajează automat
  (`%LOCALAPPDATA%\ManageBIM\Outbox\issues.txt`). În Revit se creează o vedere 3D cu aceeași cameră și același section box,
  cu elementele selectate; în Navisworks intră ca Saved Viewpoints cu comentarii.
- **Afișare simplificată la distanță**: se desenează doar ce e în câmpul vizual (nu și elementele ascunse sau tăiate
  de section box); în timpul mișcării, elementele mai mici de ~2 pixeli se sar. Imaginea statică rămâne completă.
- **Materiale mai bune**: lumină ambientală cer / sol, lumină de umplere, luciu fin pe toate suprafețele, luminile puternice nu se mai ard.
- Stabilitate: o eroare internă în testul de clash oprește testul cu mesaj, nu mai rămâne blocat.
## 0.10.2 - 2026-11-18
- Markups exportate spre Navisworks: **norul** se trimite cu festoane (ca în ManageBIM), toate liniile continue
  (`pattern=65535`); section box-ul are și cele 6 planuri + rotația cutiei, ca exportul Navisworks.

## 0.10.1 - 2026-11-18
- **Viewpoints pentru Navisworks** se scriu în unitatea documentului Navisworks (ex. inch pentru modelele deschise
  din NWD în inch), ca să ajungă la locul lor la import. Auto din model, sau aleasă în View › Options.

## 0.10.0 - 2026-11-18
- **Navisworks XML**: import și export de viewpoints (cameră, section box, comentarii, markups), export de seturi
  (search sets și seturi explicite) și de teste de clash, în formatul oficial `nw-exchange-12.0.xsd`.
- **.ifczip** se deschide direct.
- **FBX** nativ (biblioteca ufbx, MIT): obiecte, nume, ierarhie, culori de material.
- **Gratare Plant 3D**: desenate ca gratar presat (ramă, bare portante, bare transversale); dimensiunile din baza de
  date a proiectului când există.
- **Unități de afișare** mm / m pentru măsurători, distanțe și coordonate (cantitățile rămân în m / m² / m³).
- **.bimc v3**: geometria identică (doar mutată) e salvată o singură dată; proprietățile, culorile și numele rămân per element.
  Cache-urile noi nu se pot deschide cu ManageBIM 0.9 (care se reface singur din fișierul sursă).
- Navigare **Pan**, **Fit Section** + **Follow** (section box pe selecție).
- Installer într-un singur fișier cu iconiță, `ManageBIM-Setup-<versiune>.exe`.

## 0.9.0 - 2026-11-17
- STEP / IGES / BREP / FCStd fără programe externe (OpenCascade), solide ACIS din DWG, obiecte și proprietăți Plant 3D.
- Send to ManageBIM din Revit / AutoCAD / Plant 3D / Navisworks, cu actualizare live.
- Mers lin + mers pe traseu, bara de navigare, teme Dark / Light / Nord, ribbon compact.
