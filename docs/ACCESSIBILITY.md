# Accessibility

Checked in the real app with `node e2e/access.mjs`. **No real screen reader was used**, and nobody with a disability has tested it.

| What | Result |
| --- | --- |
| axe-core 4.14 on 9 screens and 8 dialogs, light and dark, WCAG 2.2 A and AA plus best practice | No open faults. Two kinds of finding were looked at and left, see below |
| Main job by keyboard alone: open the sample, fill the gaps, get fonts ready, read the licence, hand over, put away | Works, with a visible focus ring at every stop the test uses |
| Dialogs | Tab stays inside, Escape closes, focus goes back to the button that opened it |
| Text contrast | Every text colour is at least 4.5 to 1 on each ground it is used on, both themes, samples on black and on white (`tests/contrast.test.ts`, `e2e/sizes.mjs`) |
| Windows contrast themes | Selection, open tab and colour key stay visible. Checked by emulation, not by changing the computer's own setting |
| Page at 200% | Nothing on the main job is cut off |
| Reduced motion | Nothing moves |
| Meaning by colour alone | Not used: missing, warnings, on and off all have words or a sign |
| Announcements | Progress and messages are live regions |

**Left as they are:**

- axe wants every word inside a font row in the row's spoken name. The row says the family name first, then its styles, kind and whether it is on, and leaves out the drawn sample.
- The two handles that resize the side panels sit between page regions. They have names and work with the arrow keys.

axe could not decide three things by itself. Contrast over drawings and inside the palette is covered by the contrast test. The hidden focus stops at the edge of dialogs belong to Base UI and hold the focus inside. The pairing pickers are called "Heading: Fraunces" where the button shows "Fraunces".
