# Abacus icons

The icon font of the Abacus calculator. We drew every icon ourselves; none comes from another font.

```rust
use abacus_icons::{FONT, icons};

// Load FONT into your text library, then show an icon as text in that font.
let plus = icons::ADD;
```

An icon fills a square as wide and as high as the text size.

## Adding or changing an icon

1. Draw it as `svg/<name>.svg`. Any vector editor works.
2. For a new icon, add a line to `characters.txt` with the next free character. Never change the
   character of an existing icon, since apps may have stored it.
3. Run `cargo run -p icon-builder`.
4. Run `cargo run -p icon-builder -- preview target/icons.png` to see every icon at real sizes, then
   commit the changed files with your drawing. Run it from the top folder of the repository, since the
   picture's path starts there.

## Style

- The drawing is 24 by 24 units (`viewBox="0 0 24 24"`), with 2 units kept clear at each edge.
- Lines are 1.25 units thick with rounded ends and corners. Small raised or lowered characters use
  lines of 1 unit.
- One color, without transparency, gradients or text. Draw letters as lines.

The builder refuses what it cannot turn into a font, and says why:

| Not possible | What to do instead |
|---|---|
| Even-odd fill rule | Use the nonzero rule, and draw holes in the opposite direction |
| Parts of one filled shape that overlap and cancel out | Draw the parts as separate shapes |
| Dashed lines | Draw each dash as a line |
| Clips, masks and filters | Draw only what is to be seen |
| Symbols (`<symbol>`) | Use the shapes themselves. Copies of a shape (`<use>`) are fine |
| Style sheets (`<style>`) | Set the style on each shape |

## Signs

`SIGNS_REGULAR` and `SIGNS_SEMIBOLD` are small text fonts with only `−`, `√`, `π`, `θ`, `→`, `′`, `″`, `⇧`, `◆`, `⇆`, `▸`, `∞`, `∫`, `∠`, `≈`, `␣`, `⁻`, `ˣ`, `≠`, `≤`, `≥` and `Σ`. Use them after Selawik, which lacks those. Their drawings are in `signs/`, and `signs/signs.txt` has the width of
each. The baseline is 5 units above the bottom. The same command builds them.

## License

[GPL-3.0-or-later](../../LICENSE), with this exception for documents:

> As a special exception, if you create a document which uses this font, and embed this font or
> unaltered portions of this font into the document, this font does not by itself cause the resulting
> document to be covered by the GNU General Public License. This exception does not however invalidate
> any other reasons why the document might be covered by the GNU General Public License. If you modify
> this font, you may extend this exception to your version of the font, but you are not obligated to do
> so. If you do not wish to do so, delete this exception statement from your version.
