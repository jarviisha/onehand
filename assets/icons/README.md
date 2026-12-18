# Icon assets

`manifest.toml` is the source of truth for every checked-in SVG, and every icon
the app draws is checked in here and named in the registry in
`crates/ui/src/icon.rs`. Three kinds of thing live here:

- the **UI glyphs**, Lucide shapes under their Lucide names (`close` is Lucide's
  `x`, under the name the app has always drawn it by);
- a **brand mark**, which belongs to the product it stands for rather than to a
  general-purpose icon set;
- a **`-light` fork** of a glyph, rewritten to a lighter stroke for the one place
  the app draws it oversized; `manifest.toml` names it.

Run the following command after changing a mapping or a pinned version:

```sh
./scripts/sync-icons.sh
```

The script downloads the pinned release into a temporary staging directory and
publishes it only once the complete set is available. Builds never access the
network; every SVG is committed.

> Earlier sets are gone. The first was Tabler, rewritten from 2px to 2.5px on
> the way in, to survive a renderer that rasterized small vectors badly. Then
> the app drew most glyphs from its UI library's bundled Lucide set and picked
> the rest from the library's catalog. The glyphs here are the same Lucide
> drawings, fetched from Lucide itself at the release that set was packaged
> from.

## Sources and licenses

- [Lucide](https://github.com/lucide-icons/lucide), ISC. See
  `licenses/LUCIDE.txt`, which the release archive carries
  beside the binary (`licenses/LUCIDE.txt`).

Nothing here currently comes from
[Simple Icons](https://github.com/simple-icons/simple-icons) (CC0-1.0), but
`manifest.toml` still names a brand mark as something that may be checked in and
`sync-icons.sh` still knows how to fetch one. `licenses/SIMPLE_ICONS.md` stays
for that reason and says what has to be reviewed first — brand names and logos
can be protected by trademark whatever the icon set's own licence says.
