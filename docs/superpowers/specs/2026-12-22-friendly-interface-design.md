# Friendlier interface for 0.35.0

**Why:** the first contact should feel warm and clear, for someone who opens ManageBIM for the first time.

**Approaches:** A) touch-ups only (borders, corners, greys); **B) A plus a friendly start page and welcome (chosen
2026-12-22)**; C) a redesign of the ribbon, icons and themes (several days, left for 0.36).

**Design**
- Start page: a greeting, two large actions (open a model, try the demo), then the recent files with a picture. The
  side panel keeps New, Open project, Manual and the recovery; nothing is offered twice.
- Pictures: 320 x 200 PNG of the 3D view, taken after a file is opened or saved, in
  `%LOCALAPPDATA%\ManageBIM\thumbs` (never beside the user's files). None in private mode; a picture goes away with its
  entry in the Recent list.
- Welcome: three steps, the language (English / Romana) and a link to all the shortcuts.
- Ribbon: softer card and button outlines; a disabled button is never outlined. Greys easier to read. The message
  about a loaded model sits above the 3D tool bar.
- High Contrast keeps its strong outlines. Every text in English with a Romanian translation.

**Not in it:** new icons, new themes, any change in readers, exports or add-ins.
