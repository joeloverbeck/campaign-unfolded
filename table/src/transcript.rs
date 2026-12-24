//! The transcript of a played scene (docs/foundation/transcript.md, "The transcript of a
//! played scene"): one Markdown document that tells a scene of free play that has ended, beat
//! by beat and place by place, and says who perceived each passage. `campaign --transcript`
//! writes it beside the table's store.
//!
//! **The owner's alone.** It holds what their character missed, so nothing is written while the
//! scene goes on, only the owner can read the file, no seat is given it or told where it is,
//! and what stops it is told without a word of the scene.
//!
//! **What it is made from.** The scene's title and framing, and the table's record of what was
//! told, said and done, with who received each entry. It asks the scene for nothing else, so
//! the GM's preparation, the senses written for it and what a character knew at the start are
//! not in it. It reads a copy of the store ([`Store::read`]) and leaves the store as it is.
//!
//! **Places.** Each entry stands in the place it belongs to, and a passage told to characters
//! by name in each place where one of them was. Whoever is in a place perceived what stands
//! there, unless a mark before it names who did: the readers the table recorded, never worked
//! out again. A beat from before places has no headings for them.

use crate::beats::Stage;
use crate::check::Check;
use crate::places::Places;
use crate::render::{answers, list, quoted};
use crate::scene::{Pc, Scene};
use crate::store::{Event, Store, StoreError};
use crate::table::Kind;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// What the reader is told first.
const ABOUT: &str = "*This is everything that was told, said and done, also what your character \
                     did not perceive. It is for you alone. Whoever was in a place perceived \
                     what stands under it, except where it says who did. The GM was told \
                     everything.*";

/// Where the transcript of the table kept in `store` is written.
pub fn path(store: &Path) -> PathBuf {
    store.with_extension("transcript.md")
}

/// Write the transcript of `scene`, played at the table `name` and kept in `store`, in place
/// of an earlier one, and say where it is. Or why nothing is written: the scene goes on, or
/// cannot be read.
pub fn write(name: &str, store: &Path, scene: &'static Scene) -> Result<PathBuf, String> {
    let kept = |why: &str| format!("The table's store, {}, {why}", store.display());
    if !store.exists() {
        return Err(kept("is not there, so there is no scene to write."));
    }
    match crate::store::recorded_scene(store)? {
        None => return Err(kept("holds no scene yet, so there is none to write.")),
        Some(held) if held != scene.id => {
            return Err(kept("holds another scene than the table is set up for."));
        }
        Some(_) => {}
    }
    let unread = |error: StoreError| kept(&format!("cannot be read: {error}."));
    let record = Store::read(store, scene).map_err(unread)?;
    if record.beat().map_err(unread)?.stage != Stage::Ended {
        return Err(format!(
            "The scene at the table {name} has not ended, so nothing is written: its transcript \
             would show what your character has not perceived. End the scene first, also one you \
             have only left for now."
        ));
    }
    let document = Document {
        scene,
        checks: record.checks().map_err(unread)?,
        places: Places::default(),
        askers: HashMap::new(),
        out: String::new(),
    };
    let path = path(store);
    crate::private::write(&path, &document.of(&record.events().map_err(unread)?))?;
    Ok(path)
}

/// One place of a beat: what was told and done there, in order.
struct Section {
    /// `None` where the PCs are together in no named one.
    place: Option<String>,
    /// Who was there as the beat opened.
    opened: String,
    items: Vec<String>,
    /// The seat whose attempt the last of what the GM told there followed.
    follows: Option<String>,
}

/// The document as it is written, entry by entry.
struct Document {
    scene: &'static Scene,
    /// The checks called, by beat and seat.
    checks: HashMap<(u64, String), Check>,
    /// Where each PC is, and what each believes, at this point of the record.
    places: Places,
    /// Who asked each question.
    askers: HashMap<u64, String>,
    out: String,
}

impl Document {
    /// The whole document, from `events`, everything the store recorded.
    fn of(mut self, events: &[Event]) -> String {
        self.out = format!("# {}\n", line(self.scene.title));
        for paragraph in paragraphs(self.scene.framing) {
            self.paragraph(&paragraph);
        }
        self.paragraph(ABOUT);
        // Each beat runs from where it opens to where the next one does.
        let opens = |event: &Event| event.kind == Kind::Opening;
        let first = events.iter().position(opens).unwrap_or(events.len());
        self.beat(None, &events[..first]);
        for beat in events[first..].chunk_by(|_, next| !opens(next)) {
            self.beat(beat[0].beat, &beat[1..]);
        }
        // What belongs to no beat is the table's own word that the scene ends.
        let ends = events.iter().filter(|event| event.kind == Kind::Said);
        let ends: Vec<String> = ends.flat_map(|event| paragraphs(&event.text)).collect();
        if !ends.is_empty() {
            self.out.push_str("\n## The end\n");
        }
        for paragraph in ends {
            self.paragraph(&paragraph);
        }
        self.out
    }

    fn paragraph(&mut self, text: &str) {
        self.out.push_str(&format!("\n{text}\n"));
    }

    /// The beat `number`: `events` is what it holds after its opening. Nothing but the scene's
    /// end is told before the first beat, `None`.
    fn beat(&mut self, number: Option<u64>, events: &[Event]) {
        if number.is_none() && events.iter().all(|event| event.kind == Kind::Said) {
            return;
        }
        // Who goes somewhere before anything else happens is there as the beat opens.
        let mut went: Vec<(&Event, Option<String>)> = Vec::new();
        for event in events {
            let again = went
                .iter()
                .any(|(earlier, _)| earlier.speaker == event.speaker);
            if event.kind != Kind::Goes || again {
                break;
            }
            went.push((event, self.is_in(event)));
            self.places.follows(self.scene, event);
        }
        let rest = &events[went.len()..];
        let mut sections: Vec<Section> = Vec::new();
        for pc in self.scene.pcs {
            let place = self.places.of(pc.id).map(str::to_owned);
            if !sections.iter().any(|section| section.place == place) {
                let opened = self.opened(place.as_deref());
                sections.push(Section::new(place, opened));
            }
        }
        for (event, from) in went {
            self.goes(&mut sections, event, from, true);
        }
        for event in rest {
            let from = self.is_in(event);
            self.places.follows(self.scene, event);
            match event.kind {
                Kind::Said => {}
                Kind::Goes => self.goes(&mut sections, event, from, false),
                _ => self.entry(&mut sections, event),
            }
        }
        self.out.push_str(&match number {
            Some(number) => format!("\n## Beat {number}\n"),
            None => "\n## Before the first beat\n".to_owned(),
        });
        let places = sections.iter().any(|section| section.place.is_some());
        for section in sections {
            if let Some(place) = &section.place {
                self.out.push_str(&format!("\n### {}\n", line(place)));
            } else if places {
                self.out.push_str("\n### In no named place yet\n");
            }
            self.paragraph(&format!("*{}*", section.opened));
            if section.items.is_empty() {
                self.paragraph("- *Nothing was told or done here.*");
            }
            for item in &section.items {
                self.paragraph(item);
            }
        }
    }

    /// The place that the PC whose words or deed `event` is, is in, if in a named one.
    fn is_in(&self, event: &Event) -> Option<String> {
        let pc = event.speaker.as_deref()?;
        self.places.of(pc).map(str::to_owned)
    }

    /// Who is in `place` as a beat opens, and who there is mistaken about whom.
    fn opened(&self, place: Option<&str>) -> String {
        let here = self.here(place);
        let names: Vec<String> = here.iter().map(|pc| line(pc.name)).collect();
        let Some(_) = place else {
            return format!("Told to {}, except where it says who was.", list(&names));
        };
        let mut opened = format!("Here as the beat opens: {}.", list(&names));
        for mistaken in self.places.mistaken(self.scene) {
            if here.iter().any(|pc| pc.name == mistaken.pc) {
                opened.push_str(&format!(
                    " {} believes that {} is {}.",
                    line(&mistaken.pc),
                    line(&mistaken.companion),
                    if mistaken.there { "here" } else { "elsewhere" }
                ));
            }
        }
        opened
    }

    /// The PCs that are in `place`.
    fn here(&self, place: Option<&str>) -> Vec<&'static Pc> {
        let pcs = self.scene.pcs.iter();
        pcs.filter(|pc| self.places.of(pc.id) == place).collect()
    }

    /// A PC went to a place, `from` another if from a named one: each of the two tells it, with
    /// who there did not notice. When they went `as_it_opens`, a place that nobody is left in
    /// has no part in the beat, and one they are in from the start says only who is there.
    fn goes(
        &self,
        sections: &mut Vec<Section>,
        event: &Event,
        from: Option<String>,
        as_it_opens: bool,
    ) {
        let pc = self.who(event);
        let to = event.place.clone();
        let mut tells = |place: Option<String>, went: String| {
            let unnoticed = self.unnoticed(event, place.as_deref());
            self.tells(sections, place, event, format!("*{pc} {went}{unnoticed}.*"));
        };
        let goes = format!("goes to \"{}\"", line(to.as_deref().unwrap_or_default()));
        match from {
            Some(from) => {
                let comes = format!("comes from \"{}\"", line(&from));
                let from = Some(from);
                if !as_it_opens || !self.here(from.as_deref()).is_empty() {
                    tells(from, goes);
                }
                tells(to, comes);
            }
            None if as_it_opens => {}
            None => {
                tells(None, goes);
                tells(to, "comes here".to_owned());
            }
        }
    }

    /// Who in `place` did not notice that a PC went or hid, if anyone.
    fn unnoticed(&self, event: &Event, place: Option<&str>) -> String {
        let here = self.here(place).into_iter();
        let by = here.filter(|pc| event.others.iter().any(|other| other == pc.id));
        let by: Vec<String> = by.map(|pc| line(pc.name)).collect();
        if by.is_empty() {
            String::new()
        } else {
            format!(", unnoticed by {}", list(&by))
        }
    }

    /// Put `item`, what `event` is, in `place`, under whose attempt it follows.
    fn tells(
        &self,
        sections: &mut Vec<Section>,
        place: Option<String>,
        event: &Event,
        item: String,
    ) {
        let at = sections.iter().position(|section| section.place == place);
        let at = at.unwrap_or_else(|| {
            let nobody = "Nobody is here as the beat opens.".to_owned();
            sections.push(Section::new(place, nobody));
            sections.len() - 1
        });
        let section = &mut sections[at];
        // A clarification, a check and a roll concern an attempt, and nothing follows it yet.
        let follows = event.resolves.clone().filter(|_| {
            use Kind::{Goes, Hides, Narration, Notices, Speech};
            matches!(event.kind, Goes | Hides | Narration | Notices | Speech)
        });
        if let Some(by) = follows.as_deref().filter(|_| section.follows != follows) {
            let mark = format!("**What follows {}'s attempt:**", self.name(by));
            section.items.push(format!("- {mark}"));
        }
        section.follows = follows;
        section.items.push(format!("- {item}"));
    }

    /// Any other entry, in each place it belongs to.
    fn entry(&mut self, sections: &mut Vec<Section>, event: &Event) {
        if let (Kind::Question, Some(number), Some(by)) =
            (event.kind, event.question, &event.speaker)
        {
            self.askers.insert(number, by.clone());
        }
        let Some(words) = self.words(event) else {
            return;
        };
        for place in self.belongs_to(event) {
            let mark = self.mark(event, place.as_deref());
            let mark = mark.map(|mark| format!("*({mark})* ")).unwrap_or_default();
            self.tells(sections, place, event, format!("{mark}{words}"));
        }
    }

    /// The places `event` belongs to: the one recorded with it, or for a passage told by name
    /// each place where a reader is, or else where the PC it concerns is.
    fn belongs_to(&self, event: &Event) -> Vec<Option<String>> {
        let of = |pc: &str| self.places.of(pc).map(str::to_owned);
        if event.place.is_some() {
            return vec![event.place.clone()];
        }
        let asker = event.question.and_then(|number| self.askers.get(&number));
        let whose = event.speaker.as_ref().or(event.resolves.as_ref());
        let passage = matches!(event.kind, Kind::Narration | Kind::Speech);
        if let Some(whose) = whose.or(asker).filter(|_| !passage) {
            return vec![of(whose)];
        }
        let mut places = Vec::new();
        for pc in self.told(event) {
            let place = of(pc.id);
            if !places.contains(&place) {
                places.push(place);
            }
        }
        places
    }

    /// The PCs that `event` reached.
    fn told(&self, event: &Event) -> Vec<&'static Pc> {
        let told = |pc: &&Pc| event.audience.iter().any(|seat| seat == pc.id);
        self.scene.pcs.iter().filter(told).collect()
    }

    /// What marks `event` in `place`: where it is heard from, and who perceived it when that is
    /// not whoever is there. What stays between a player and the GM says so.
    fn mark(&self, event: &Event, place: Option<&str>) -> Option<String> {
        use Kind::{Answer, Hides, Notices, Question, Whispering};
        use Kind::{Check, Clarification, Clarified, Hidden, Pass, Roll, Withdrawal};
        let heard = event.heard_from.as_ref();
        let heard = heard.map(|from| format!("Heard from {}", line(from)));
        let told = self.told(event);
        let names = |pcs: &[&Pc]| list(&pcs.iter().map(|pc| line(pc.name)).collect::<Vec<_>>());
        let between = matches!(
            event.kind,
            Answer
                | Check
                | Clarification
                | Clarified
                | Hidden
                | Pass
                | Question
                | Roll
                | Withdrawal
        );
        let who = match told.as_slice() {
            // These say in their own words who sees it, or who does not notice it.
            _ if matches!(event.kind, Hides | Notices | Whispering) => None,
            [one] if between => Some(format!("Between {} and the GM", line(one.name))),
            _ => {
                let here = self.here(place);
                let (with, elsewhere): (Vec<&Pc>, Vec<&Pc>) = told
                    .iter()
                    .partition(|pc| here.iter().any(|with| with.id == pc.id));
                match (with.len() == here.len(), elsewhere.as_slice()) {
                    (true, []) => None,
                    (true, _) => Some(format!(
                        "Perceived here, and by {} elsewhere",
                        names(&elsewhere)
                    )),
                    (false, []) => Some(format!("Perceived by {} alone", names(&with))),
                    (false, _) => Some(format!(
                        "Perceived by {} here, and by {} elsewhere",
                        names(&with),
                        names(&elsewhere)
                    )),
                }
            }
        };
        // A whisper to a companion who had slipped away reached nobody.
        let to = event.whispers_to.as_deref();
        let unheard = to.filter(|to| {
            event.kind == Kind::Whisper && !event.audience.iter().any(|seat| seat == to)
        });
        let who = match (who, unheard) {
            (who, Some(to)) => {
                let by = names(&told);
                let who = who.unwrap_or_else(|| format!("Perceived by {by} alone"));
                Some(format!("{who}: {} is not here", self.name(to)))
            }
            (who, None) => who,
        };
        match (heard, who) {
            (Some(heard), Some(who)) => Some(format!("{heard}. {who}")),
            (heard, who) => heard.or(who),
        }
    }

    /// What `event` tells, or `None` for what the document tells in its headings and marks.
    fn words(&self, event: &Event) -> Option<String> {
        let who = self.who(event);
        let of = event.resolves.as_deref().map(|seat| self.name(seat));
        let of = of.unwrap_or_else(|| "someone".to_owned());
        let to = event.whispers_to.as_deref().map(|seat| self.name(seat));
        let to = to.unwrap_or_else(|| "someone".to_owned());
        let check = || {
            let of = event.resolves.clone().or(event.speaker.clone())?;
            self.checks.get(&(event.beat?, of))
        };
        let (lead, text) = match event.kind {
            Kind::Said | Kind::Opening | Kind::Outcome | Kind::Goes => return None,
            Kind::Narration => (None, event.text.clone()),
            Kind::Speech | Kind::Words => (Some(format!("{who}:")), quoted(&event.text)),
            Kind::Whisper => (
                Some(format!("{who} whispers to {to}:")),
                quoted(&event.text),
            ),
            Kind::Whispering => {
                let told = self.told(event).into_iter();
                let see: Vec<String> = told.map(|pc| line(pc.name)).collect();
                if see.is_empty() {
                    return None;
                }
                return Some(format!(
                    "*{} can see that {who} whispers to {to}.*",
                    list(&see)
                ));
            }
            Kind::Hides => {
                let place = self.is_in(event);
                let unnoticed = self.unnoticed(event, place.as_deref());
                return Some(format!("*{who} hides{unnoticed}.*"));
            }
            Kind::Notices => {
                let noticed: Vec<String> = event.others.iter().map(|pc| self.name(pc)).collect();
                let noticed = list(&noticed);
                return Some(if event.place.is_some() {
                    format!("*{who} notices {noticed} here.*")
                } else {
                    format!("*{who} notices that {noticed} is not here.*")
                });
            }
            Kind::Attempt => (Some(format!("{who} attempts:")), event.text.clone()),
            Kind::Hidden => (
                Some(format!("{who} attempts, hidden from the others:")),
                event.text.clone(),
            ),
            Kind::Pass => (Some(format!("{who} passes.")), String::new()),
            Kind::Question => (Some(format!("{who} asks the GM:")), event.text.clone()),
            Kind::Answer => {
                let asker = event.question.and_then(|number| self.askers.get(&number));
                let asker = asker.map_or_else(|| "someone".to_owned(), |seat| self.name(seat));
                (
                    Some(format!("{}:", answers(&asker, event.reply))),
                    event.text.clone(),
                )
            }
            Kind::Clarification => (
                Some(format!("The GM asks about {of}'s attempt:")),
                event.text.clone(),
            ),
            Kind::Clarified => (Some(format!("{who} clarifies:")), event.text.clone()),
            // The attempt stands above, in each of its parts.
            Kind::Withdrawal => (Some(format!("{who} withdraws the attempt.")), String::new()),
            Kind::Check => {
                let stakes = check().map(|check| format!(", {}", check.stakes()));
                let stakes = stakes.unwrap_or_default();
                (
                    Some(format!(
                        "The GM calls a check on {of}'s attempt{stakes}. At risk:"
                    )),
                    event.text.clone(),
                )
            }
            Kind::Roll => {
                let rolled = check().map(Check::outcome).unwrap_or_default();
                (Some(format!("{who} rolls {rolled}.")), String::new())
            }
        };
        let lead = lead.map(|lead| format!("**{lead}**"));
        let mut paragraphs = paragraphs(&text).into_iter();
        let first: Vec<String> = lead.into_iter().chain(paragraphs.next()).collect();
        let mut words = first.join(" ");
        for more in paragraphs {
            words.push_str(&format!("\n\n  {more}"));
        }
        Some(words)
    }

    /// Whose words or deed `event` is: a PC, or the non-player character the GM named.
    fn who(&self, event: &Event) -> String {
        let npc = event.npc.as_deref().map(line);
        npc.or_else(|| event.speaker.as_deref().map(|seat| self.name(seat)))
            .unwrap_or_else(|| "Someone".to_owned())
    }

    /// The name of the PC at `seat`.
    fn name(&self, seat: &str) -> String {
        let known = self.scene.seat(seat);
        known.map_or_else(|| "Someone".to_owned(), |pc| line(pc.name))
    }
}

impl Section {
    fn new(place: Option<String>, opened: String) -> Self {
        Self {
            place,
            opened,
            items: Vec::new(),
            follows: None,
        }
    }
}

/// `text` on one line, to be read as it was written.
fn line(text: &str) -> String {
    plain(&text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Each line of `text` that holds anything, as a paragraph to be read as it was written: a
/// line that looks like a heading or a list is none, and what was told cannot be taken for a
/// place or a beat of the document.
fn paragraphs(text: &str) -> Vec<String> {
    let lines = text.split(['\n', '\r', '\u{2028}', '\u{2029}']);
    let blank = |c: char| c.is_whitespace() || c.is_control();
    let lines = lines.map(|line| line.trim_matches(blank));
    let lines = lines.filter(|line| !line.is_empty());
    lines
        .map(|text| {
            let plain = plain(text);
            // At its start, these open a list, a quotation or a rule.
            let number = plain.trim_start_matches(|c: char| c.is_ascii_digit());
            let digits = plain.len() - number.len();
            if plain.starts_with(['-', '+', '=', '>']) {
                format!("\\{plain}")
            } else if digits > 0 && number.starts_with(['.', ')']) {
                format!("{}\\{number}", &plain[..digits])
            } else {
                plain
            }
        })
        .collect()
}

/// `text` with whatever Markdown would read in it escaped, and no control character.
fn plain(text: &str) -> String {
    let mut plain = String::new();
    for c in text.chars() {
        if matches!(
            c,
            '\\' | '`' | '*' | '_' | '#' | '<' | '[' | '~' | '&' | '$'
        ) {
            plain.push('\\');
        }
        plain.push(if c.is_control() { ' ' } else { c });
    }
    plain
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulldown_cmark::{Event as Read, Options, Parser, Tag, TagEnd};

    /// What a Markdown reader shows of `text`, which must be one paragraph of plain words.
    fn shown(text: &str) -> String {
        let mut shown = String::new();
        // A reader that turns `--` into a dash changes how the words look alone.
        let options = Options::all().difference(Options::ENABLE_SMART_PUNCTUATION);
        for read in Parser::new_ext(text, options) {
            match read {
                Read::Start(Tag::Paragraph) | Read::End(TagEnd::Paragraph) => {}
                Read::Text(words) => shown.push_str(&words),
                other => panic!("{text:?} is read as {other:?}"),
            }
        }
        shown
    }

    #[test]
    fn what_was_told_is_shown_as_it_was_whatever_markdown_would_make_of_it() {
        for told in [
            "# Beat 9",
            "- one",
            "+ one",
            "> She said",
            "---",
            "===",
            "12. Midnight",
            "1) First",
            "*Now* or _never_, **never**",
            "<!-- hush --> <b>hush</b>",
            "[here](x) `x` ~~y~~ [^1] ![x](y)",
            "a \\ b &amp; c | d",
            "| a | b |",
            "```sh",
            "$x$ and $$y$$",
        ] {
            let paragraphs = paragraphs(told);
            assert_eq!(paragraphs.len(), 1, "{told:?}");
            assert_eq!(shown(&paragraphs[0]), told);
        }
        // Ordinary prose stands in the document as it was told.
        let prose = "At 5.30 - no, 6: \"Wait!\" (50% off), it's 2 > 1.";
        assert_eq!(paragraphs(prose), [prose]);
        // Each line is a paragraph of its own, and nothing else is.
        assert_eq!(
            paragraphs("One\r\n\r\n    Two\rThree\u{2028}Four\n  "),
            ["One", "Two", "Three", "Four"]
        );
        assert_eq!(paragraphs("\u{1b}[31mred"), ["\\[31mred"]);
        assert_eq!(line(" In the\n mill "), "In the mill");
    }
}
