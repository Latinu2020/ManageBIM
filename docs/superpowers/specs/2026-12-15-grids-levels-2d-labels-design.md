# Grids, levels and 2D labels - short design

**Why:** defining the grid and the levels takes too many steps when the spacing is not regular, and in the 2D
drawings the bubbles and level labels lie on top of each other when grids or levels are close (seen on Snowdon
Towers: bubbles `(3)(2)(1)(B)` piled up, levels `L1_35_Low / L1_37_Med / L1_43_High` a few cm apart).

**Approved by the user (15 Dec 2026):** a spacing written short, "N storeys x height", bubbles at both ends,
level labels in a column, text never upside down, a label that would overlap moves instead of disappearing.

## What changes

1. **Grid generator - spacing written short.** In *Grids > Generate a grid*, each direction gets a spacing text
   instead of count + one spacing: `3x6, 7.5` = three bays of 6 m then one of 7.5 m (4 bays, 5 axes). `*` and
   the Romanian `×` work as well as `x`; `,` `;` or spaces separate; a decimal comma inside a number is not
   supported (use `.`). An empty text = no axes in that direction. A wrong text shows the error under the field
   and does not generate. The per-axis table (tag, ends, add, delete) already exists and stays.
2. **Levels - N storeys x height.** In *Levels*, a row "Add [N] storeys of [h] m" adds N levels above the highest
   (or from 0.00 when there are none), named `Level k` like the existing ➕ button.
3. **2D plan (cut at a level):** each grid gets a bubble at **both** ends. Bubbles of parallel grids closer than
   one bubble are staggered: every second one moves outward by one bubble diameter, with a short leader line to
   the grid end, so none overlap.
4. **2D section:** the level labels stay in their column on the right; when two labels would overlap, the upper
   one slides up just enough, with a short leader from the triangle to the text. The grid bubbles on top are
   staggered like in plan.
5. Text never upside down: the existing `read_angle` already does it for dimensions; nothing new is rotated.

## Not in scope

The 3D viewport labels, curved or radial grids, level labels in plan, the DXF grid export (`grid_dxf`).

## Approaches

- **Chosen:** small pure functions (`parse_spacing`, `stagger`, `slide_apart`) used by the existing
  `generate_grid`, `plan_grid_annotations` and `section_annotations`; each tested alone.
- Rejected: a general label-placement engine for all 2D texts (big, and the tags already avoid each other);
  a separate grid editor window (the table already exists).
