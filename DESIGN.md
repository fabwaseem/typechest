# Typechest design

A printer's type cabinet. The fonts are the only show, so everything around them is neutral,
quiet and wide. Two materials carry the identity: **letterpress blue** means *on* or *selected*,
and **brass** is hardware (label holders and the rules between compartments). Nothing else is coloured,
apart from a warning red used only for damage.

## Signature: the drawer

Each family is the front of a drawer: a brass label holder with the name on the left, the family set
in your own words across the front. Pull it and a type case slides out beneath: one compartment for
each style, divided by brass rules and lit from above. It is the main list, not a picture: the
compartments hold the switches, the arrow keys walk through them, and Right and Left pull and push.

The switch is a **sort**, a single piece of type seen from the side with its nick. Inked blue is on.

## Second signature: print registration

A missing font is judged the way a printer judges colours. The client's letters are printed in grey, the
font you own over them in letterpress blue. Each word starts at the same point, so what sticks out is a real
difference. Colours are `reg-own` and `reg-new`. They follow the ground, like all samples.

A job reads from left to right: files on top, the fonts they need on the left, one font in detail on the
right. One blue button at a time names the next step: fill the gaps, get ready, hand over.

## Palette (`src/styles/tokens.css`)

| Token | Light | Dark | Use |
|---|---|---|---|
| `carcass` | `#e4e5e5` | `#191918` | title bar, status bar, sidebar |
| `front` | `#f7f7f7` | `#242423` | drawer fronts, panels |
| `sheet` | `#ffffff` | `#2c2c2a` | fields, menus, dialogs |
| `well` | `#d9dada` | `#141413` | inside an open drawer |
| `ink` / `soft` / `faint` | `#17181a` / `#4c4f53` / `#5f6367` | `#efefec` / `#b9b9b3` / `#9b9b94` | text |
| `rule` / `rule-strong` | `#d0d2d3` / `#a0a3a6` | `#383835` / `#64645e` | lines, field edges |
| `blue` / `blue-wash` | `#1d3fa6` / `#e3e8f7` | `#9db4ff` / `#262e4a` | on, selected, focus, main button |
| `brass` / `brass-dim` | `#ab8436` / `#cdb27c` | `#a98a4c` / `#5d5033` | label holders, compartment rules |
| `red` | `#a62b1f` | `#f09a8c` | damaged |

Light is a well-lit composing room, dark is the same room with one lamp: brass drops back and blue
lifts so it still reads as ink. Neither is an inversion of the other. The **ground** button turns only
the sample areas from paper to black, whatever the theme.

## Type

**Geist** variable for the whole interface, 13 px at weight 440, titles 600. Numbers are tabular.
Sizes: 11, 12, 13, 15, 20. Sentence case. No second typeface: the user's fonts are the second typeface.
A character that a font lacks is drawn as an empty box, never quietly borrowed from another font.

## Space and shape

4 px grid. Controls 28 px, title bar 40 px, status bar 28 px. Fields and buttons have a 3 px radius,
menus and dialogs 6 px, drawers and compartments none, because wood is cut square. Shadows appear only where one
thing really sits on another: an open drawer, a menu, a dialog.

## Motion

A drawer opens in 180 ms with its case sliding from behind the front. Menus 120 ms, dialogs 160 ms. Moving with the
keyboard, filtering and typing change at once. `prefers-reduced-motion` removes the rest.

## Words

*Turn on* and *turn off*, not activate and install. *Drawer* appears only in tips; the word for a group is
*family*. Messages live in the status bar at the foot of the window, where they cannot cover anything.
