# The window's typefaces

The window draws with these faces and no other. They are built into the program, and no face of the system is used. Alegreya sets what is said, Kreon sets names, and Atkinson Hyperlegible Next sets the table's own words. A character that none of them holds shows as a visible replacement, not as nothing.

Every file is an unmodified copy under the SIL Open Font License 1.1, which permits redistribution with its licence text. `SHA256SUMS` lists each file's digest; the window's tests hold the faces it draws with to it, and `sha256sum --check --quiet SHA256SUMS` checks it from this folder.

The files are the design studies' copies in [`art/fonts`](../../art/fonts/README.md), with the same digests. That README says where each came from. For Kreon and Atkinson Hyperlegible Next, the `google/fonts` commit they were fetched from was not recorded.

| Family | Files | Licence text |
|---|---|---|
| Alegreya | `Alegreya[wght].ttf`, `Alegreya-Italic[wght].ttf` | `Alegreya-OFL.txt` |
| Kreon | `Kreon-wght.ttf` | `Kreon-OFL.txt` |
| Atkinson Hyperlegible Next | `AtkinsonHyperlegibleNext-wght.ttf` | `AtkinsonHyperlegibleNext-OFL.txt` |
