# Typefaces of the design studies

These files let FigCraft redraw the boards of [round 1](../rounds/01-conversation/README.md). FigCraft loads each one with `text.loadFont`; nothing here is installed on the machine or read by the application.

Every file is an unmodified copy under the SIL Open Font License 1.1, which permits redistribution with its licence text. `SHA256SUMS` lists each file's digest; check them with `sha256sum --check --quiet SHA256SUMS` from this folder.

| Family | Files | Licence text | Where the copy came from | Used by |
|---|---|---|---|---|
| Alegreya | `Alegreya[wght].ttf`, `Alegreya-Italic[wght].ttf` | `Alegreya-OFL.txt` | Google Fonts repository `google/fonts`, `ofl/alegreya/`, commit `3be84ecb1cb6f259e6766badc72d86fcb28f5232`. The upright face is Between Tides' copy, with the digest its `SHA256SUMS` records. The italic was fetched from the same commit on 2026-12-15. | Alternative A |
| Alegreya Sans | `AlegreyaSans-Regular.ttf`, `AlegreyaSans-Medium.ttf`, `AlegreyaSans-Bold.ttf` | `AlegreyaSans-OFL.txt` | The same commit, `ofl/alegreyasans/`, as Between Tides' copies with the digests it records. | Alternative A |
| Kreon | `Kreon-wght.ttf` | `Kreon-OFL.txt` | Mudsong's copy, fetched on 2026-11-12 from `ofl/kreon/` of `google/fonts` and renamed. Mudsong did not record the commit. | Alternative B |
| Atkinson Hyperlegible Next | `AtkinsonHyperlegibleNext-wght.ttf` | `AtkinsonHyperlegibleNext-OFL.txt` | Mudsong's copy, fetched on 2026-11-12 from `ofl/atkinsonhyperlegiblenext/` of `google/fonts` and renamed. Mudsong did not record the commit. | Alternative B |

Alternative C is set in Lato and Noto Serif as installed on the owner's machine (Ubuntu packages `fonts-lato` 2.015 and `fonts-noto-core` 20201225). Both are under the SIL Open Font License 1.1. They are not copied here.

The window ships its own copies of Alegreya, Kreon and Atkinson Hyperlegible Next, with their licence texts and digests, in [`window/fonts`](../../window/fonts/README.md). Those copies are these files, unchanged. Nothing else in the application uses these typefaces.
