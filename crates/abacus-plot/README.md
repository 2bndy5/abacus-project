# abacus-plot

Reads curves, chooses the points to draw, and answers questions about them: zeros, peaks, crossings, slopes, areas and
lengths. It does not draw anything itself, works without the standard library, and has no unsafe code.

```rust
use abacus_cas::Limits;
use abacus_plot::{Curve, Plane, Search, Trace};

let curve = Curve::read("x^2-2", &Limits::DEFAULT)?;
// 320 by 320 points, from -10 to 10.
let view = Plane { center: [0.0, 0.0], scale: [0.0625, 0.0625], size: [320.0, 320.0] };

// Points to draw, in unbroken pieces.
let mut trace = Trace::new(curve.path().clone(), view.across());
while !trace.work(&view, 1000) {}
assert_eq!(trace.lines().len(), 1);

let mut search = Search::new(vec![Some((curve, view.across()))], view);
while !search.work(1000) {}
let zero = &search.specials().unwrap()[2];
assert_eq!(zero.point[0].text, "1.414213562…");
# Ok::<(), abacus_plot::Mistake>(())
```

- **A curve** is `x^2`, `y = x^2`, `(cos(t), sin(t))` or `r = 1+cos(θ)`. Angles are in radians.
- **All work is done in steps.** `work(n)` stops after about `n` evaluations and says whether it is done, so that a
  program without threads stays usable.
- **Points** are closer where a curve bends, and a line is broken at a gap or jump.
- **Numbers** have ten digits at most, and end in `…` if they are not exact.
- **Not found:** places where two curves that are not functions touch and bend alike, since they could also lie on each
  other there.

`Path` and `Trace` work with any number of coordinates. Only the plane has a way to look at it so far.

Turn the default feature `sync` off for chips without atomic instructions, such as the first Raspberry Pi Pico.

## License

[GPL-3.0-or-later](../../LICENSE)
