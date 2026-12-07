The Windows icon's 16, 20, 24 and 32 px sizes, each drawn on its own pixel grid (whole-pixel edges, no rims, a bolder
arrow) because the full drawing in `../icon.svg` blurs at those sizes. `../make.sh` packs them into the `.ico`; 40 px
and up, and the Mac and Linux icons, come from `../icon.svg`. At 16 px keep at least 1 px of lid white on each side of
the arrowhead and 1 px of blue above the shaft. Mockup: `design/windows/small-icon-mockup.png`.
