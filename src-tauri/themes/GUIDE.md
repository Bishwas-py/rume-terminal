# Rume themes

Every `.css` file in this folder is a theme. Rume loads the chosen one after its own styles and reloads it the moment the file is saved, so edits show up live.

## Colors

Set these on `:root`. Set `color-scheme` to `light` or `dark` too.

| Variable | Used for |
|---|---|
| `--bg` | terminal and main background |
| `--side` | sidebar, title bar, popovers |
| `--line` | dividers and borders |
| `--text`, `--dim` | main and quiet text |
| `--soft`, `--sel` | hover and selected rows |
| `--accent`, `--onaccent` | the one accent color, and text on it |
| `--ok` | running state |
| `--shade` | shadows |
| `--term-bg`, `--term-fg`, `--term-cursor`, `--term-sel` | terminal colors (default to the ones above) |
| `--term-font`, `--term-font-size` | terminal font |
| `--ansi-red`, `--ansi-bright-red` and the same for black, green, yellow, blue, magenta, cyan, white | the terminal's 16 colors (optional) |
| `--ui-font`, `--ui-size`, `--r` | font, size and corner radius of everything outside the terminal |
| `--mono` | monospace text outside the terminal |
| `--nav-w`, `--aside-w` | sidebar and right column widths |

## Layout

The window is `header` above `.body`. `.body` holds three columns in order: `nav` (folders), `main` (terminal), `aside` (log above assets).

| Selector | What it is |
|---|---|
| `nav .roots` | projects folders at the top of the sidebar |
| `nav .folders` | the folder list |
| `main .screen` | the terminal area |
| `main .status` | the bar under the terminal |
| `aside .log` | the thinking log |
| `aside .assets` | files, flow and shell tabs |

Anything CSS can do works here. Some examples:

```css
.body { flex-direction: row-reverse; }   /* sidebar on the right */
aside { order: -1; }                     /* log and assets on the left */
aside .assets { display: none; }         /* only the log */
aside { flex-direction: column-reverse; }/* assets above the log */
```

Keep one accent color. Do not edit the built-in files (system, paper, night, focus): Rume rewrites them on every launch. Copy one under a new name instead.
