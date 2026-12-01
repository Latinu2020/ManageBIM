# ManageBIM - design direction

The interface guidelines behind the ManageBIM design (moved here from the README).


> **Visual direction:** professional, clear and calm. A BIM workspace where the model stays in the foreground and commands are found naturally.

This section summarises the interface guidelines behind the current design. They refine hierarchy, spacing, contrast and component consistency — they do **not** remove or change any capability.

<img src="images/main-window.png" alt="ManageBIM workspace" width="920">

### Principles

- **The model leads:** the 3D viewport remains the focal point.
- **Clarity before decoration:** less visual noise, better grouping, discreet separators.
- **Consistency:** the same rules for controls, icons and states across the whole application.
- **Accessibility:** selection and focus are obvious, never communicated by colour alone.
- **No regressions:** no existing function or capability is removed or altered.

### Layout that stays familiar

| Area | Role |
|---|---|
| Top bar | File and main commands |
| Left panel | Model tree, search and navigation |
| Centre | 3D viewport and view controls |
| Right panel | Properties of the selected element |
| Bottom panel | Find items, conditions and results |

Panels stay resizable and dockable. The arrangement is recognisable; only presentation is refined.

### Visual rules

| Role | Reference colour | Use |
|---|---|---|
| Main background | `#2E3440` | General background |
| Panels | `#3B4252` | Tree, Properties, Find and toolbar |
| Raised surface | `#434C5E` | Hover and secondary areas |
| Separators | `#4C566A` | Discrete lines between panels |
| Primary text | `#ECEFF4` | Titles, values and content |
| Secondary text | `#D8DEE9` | Labels and auxiliary information |
| Accent | `#88C0D0` | Actions, selections and active indicators |
| Focus | `#8FBCBB` | Visible outline for keyboard navigation |

Verify final combinations with a contrast tool — WCAG AA targets: at least **4.5:1** for normal text and **3:1** for relevant UI graphics. Typography uses the native system UI font at three levels: panel titles 15–16 px semibold, text and values 13–14 px regular, labels and metadata 12–13 px medium. Spacing follows an 8 px scale: 8 px between related controls, 16 px standard panel padding, 24 px between large sections. Tree rows keep uniform height and indentation.

### Zone styling

- **Top bar** — group commands by purpose, keep separators discreet, highlight the active tab with a persistent accent, keep labels on frequent commands and add concise tooltips to icon-only controls.
- **Left panel (Tree / Search)** — an easy-to-find search field, one alignment and row height for every tree level, selection marked by a distinct background *and* a redundant indicator, full name shown on hover when truncated.
- **3D viewport** — the model stays the main point of interest; navigation tools and axes are discreet but visible; selected elements get a clear outline and/or tint; the selection mode and Find actions give visible feedback.
- **Right panel (Properties)** — selection stays in sync with the tree and viewport; existing fields are grouped by spacing and consistent headings; labels differ from values by weight and contrast.
- **Bottom panel (Find / Conditions / Results)** — conditions and results are clearly separated; the condition count, scope and result count stay visible; **Find All** is the primary action, Clear and Save search are secondary; zero results show a concise, useful message.

<table>
<tr>
<td width="50%"><img src="images/clash-detective.png" alt="Clash Detective"><br><sub><b>Coordination</b> — clear status, properties and results in one place.</sub></td>
<td width="50%"><img src="images/drawing-2d.png" alt="2D drawing"><br><sub><b>Drawings</b> — visible and hidden lines with technical line weights.</sub></td>
</tr>
</table>

### Interactive states

- **Hover:** a discreet surface change.
- **Selected / active:** a persistent, visible style, consistent in tree, toolbar and results.
- **Focus:** a clear outline for keyboard navigation.
- **Disabled:** a distinct but still legible appearance.
- **Loading / empty:** a concise, useful status message — no panel looks stuck or broken.

### Acceptance criteria

- Existing functions and capabilities are preserved; the main panels and the 3D area remain easy to identify.
- The same selection state is reflected in the tree, viewport and Properties.
- Typography, colours and spacing are consistent; normal text reaches at least 4.5:1 and relevant UI elements at least 3:1.
- Hover, selected, focus and disabled states are distinguishable without relying on colour alone.
- No function is hidden or removed as part of a visual-only change.

<sub>The palette values above are a design reference; the shipped themes are Studio, Dark, Light, Tokyo Night, Nord and High Contrast (WCAG AA). See the [Gallery](../README.md#gallery) for more screenshots.</sub>
