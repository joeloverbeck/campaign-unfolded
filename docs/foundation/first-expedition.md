# The first expedition

## Selected starting package

Use **Forbidden Lands, first edition**, as the first rules implementation, with **a bounded expedition to Weatherstone** as the first published adventure. Use the actual core books and applicable official errata for character creation and mechanics. Freeze the exact printing, document hashes, and selected optional rules before implementation; do not mix the quickstart, a generic Year Zero SRD, and full core rules as if they were interchangeable.

The owner selected this expedition because Forbidden Lands foregrounds exploration, survival, and travel roles, and provides a setting in which the party can pursue its own course. Weatherstone is included as a complete adventure site in the publisher's free quickstart. A single expedition is a manageable first objective with potential continuity afterward. This is a fit judgment, not a claim that one introductory site will exercise every faction or relationship mechanic. [S05](https://freeleaguepublishing.com/games/forbidden-lands/) [S06](https://freeleaguepublishing.com/shop/forbidden-lands/free-quickstart-pdf/)

The owner receives only the player-facing premise and character-creation constraints. The GM prepares the site's secrets privately. Define completion as resolution of the expedition's agreed objective, including a consequential retreat or failure when appropriate, followed by an aftermath checkpoint. Do not force the party to exhaust every room to claim completion.

The implementation target is faithful first-edition core support. The first release must support all core character options it offers, the admitted party, and the complete selected adventure. Do not solve missing coverage by quietly removing a legal core option the owner selected; an intentional restriction of core character options is a proposed scope change. It must not advertise full-core coverage until a source-traced coverage matrix establishes it. Optional supplements, all published campaigns, and comprehensive setting-wide simulation are outside release one.

## Alternatives considered

| Candidate | Why it remains relevant | Selection or reason to revisit |
| --- | --- | --- |
| Forbidden Lands / Weatherstone | Strong fit for exploration and resource decisions, with continuing-world potential. | Selected, subject to G0 and the later implementation checks. |
| Dragonbane / Riddermound | The publisher offers a compact introduction and a core set with a connected adventure collection. [S07](https://freeleaguepublishing.com/shop/dragonbane/quickstart-guide/) | A good fallback for a narrower fantasy start; the survival emphasis of Forbidden Lands more directly fits the desired play. |
| Traveller / Death Station or Stranded | A science-fiction route with complete introductory adventures; Stranded expressly emphasizes survival. [S08](https://www.mongoosepublishing.com/products/starterpack) | Remains the preferred comparison if the owner later prioritizes a science-fiction crew. The available introductory package is not evidence that all desired careers/options are covered. |
| Call of Cthulhu / The Haunting | An accessible published introduction to investigative horror. [S09](https://www.chaosium.com/cthulhu-quickstart/) | Mystery solving was not among the owner's three highest-priority activities. |

Do not invent a homebrew ruleset for release one. It would add game-design uncertainty to the already substantial GM, scheduling, and persistence problem. A tiny original rules fixture may exist for software tests; it is not the promised game.

## Research boundary

The founding research used publisher descriptions, an introductory Forbidden Lands sample, official character sheets, indexed official errata/license material, and the technical/research sources in the [source register](sources.md). It did **not** obtain and verify the complete paid Forbidden Lands core books or run Weatherstone. Some publisher pages/PDFs were searchable but could not be fully opened. Consequently, the first-game decision leaves open exact death probabilities, exhaustive rule formulas, adventure statistics, or scene solutions.

**Gate G0:** before implementing system-specific mechanics, acquire the lawful source corpus, verify the adventure's fit and complete contents, identify its software-distribution basis, and produce the coverage matrix. If this exposes a material mismatch, document it and return the choice to the owner. Do not silently substitute another game or label a generic Year Zero implementation “Forbidden Lands.”

## What to obtain for G0

| English first-edition source | How to obtain it | Use in preparation |
| --- | --- | --- |
| *Player’s Handbook* and *Gamemaster’s Guide* | One purchase of the [Forbidden Lands Core Game PDFs](https://www.drivethrurpg.com/en/product/258593/forbidden-lands-core-game) covers the core books. Free League also includes PDFs with its [Core Boxed Set](https://freeleaguepublishing.com/shop/forbidden-lands/core-boxed-set/). | Use both books for the full rules. Keep the map and *Legends & Adventurers* booklet if supplied with the set. Record any optional procedure chosen for this party. |
| *Forbidden Lands Quickstart* | [Free English quickstart from Free League](https://freeleaguepublishing.com/shop/forbidden-lands/free-quickstart-pdf/) | Contains the complete Weatherstone site. Preparation checks its adventure material against the supplied GM book and applicable corrections. |
| *Forbidden Lands Errata* | [Official English errata PDF](https://freeleaguepublishing.com/wp-content/uploads/2023/09/FBL-ENG_errata-1.pdf) | Identify the printing of each supplied book and which corrections it already incorporates. Keep unresolved differences explicit. |

Supply the downloaded files in an owner-designated private folder outside the checkout. The preparation role can consult the [publisher’s licensing references](private-data.md) directly. The owner can leave the GM book, adventure and errata unopened.

To read the PDFs in place, set `CAMPAIGN_UNFOLDED_PDF_ROOT` to the absolute path of that folder in the environment that launches Codex. The [campaign PDFCraft configuration](../../.codex/config.toml) picks it up at startup. Verify access by opening the *Player’s Handbook* and extracting readable text from one player-facing page. Report only whether the check succeeded.

## How to judge the source review

The preparation role uses the actual files to record source identities, printings, digests and page or section references privately. Follow the expedition from legal character creation through a possible retreat and its aftermath. Identify the rule families and interactions it needs, where the sources govern them, what remains ambiguous, and one difficult case that a future implementation should check against the books. Record a distribution basis or an unresolved restriction for each proposed component.

The owner receives a short text brief with the player-facing premise, character-building constraints, available options, and any missing input or decision. A privileged reader must be able to trace a consequential conclusion to the supplied printing and reproduce the basis for it. For example, check whether a cited correction is already present in the book. If a necessary file is missing, the brief names the file and the decision it blocks. Site details, private paths, source-derived coverage and GM findings stay outside the public repository.

Begin readback with the exact final owner brief. Give it to a fresh reader with only player-facing context. Using the brief alone, the reader should be able to begin a legal character concept or identify the decision or input they need. The same reader can then check the privileged findings. Limit each source lookup to the passage needed and filter the result before displaying tool output. Keep the locator and finding in the private preparation record. Return only a spoiler-free result to the owner, omitting source excerpts and purchase watermarks.

This handoff prepares a decision about implementing the selected game. The first Rust workspace and its first exercised shared dependency belong to a subsequent implementation spec. The desktop visual review begins when a selected slice introduces a player-facing interaction that needs one.
