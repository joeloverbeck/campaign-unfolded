# Transcript and audio handoff

## What is recorded

**LOG-01:** Record accepted GM narration, NPC speech, PC speech, out-of-character discussion, private messages, action declarations, adjudications, authorized dice outcomes, mechanical consequences, scene changes, information disclosures, session/adventure boundaries, and corrections. Distinguish an attempted action from a successful action.

**LOG-02:** Do not use the CLI's raw conversation log as the campaign transcript. It may contain tool plumbing, secrets from a privileged role, or unrelated material. Record intentional game communications and domain events through the server. Hidden model reasoning is neither required nor exported. Deliberately authored GM preparation notes and seat notes are separate private game artifacts with their own audiences. The owner's [journal](playing.md#the-journal) is neither: it enters no transcript or export.

**LOG-03:** Preserve identities at two levels: the table seat that produced the contribution and the fictional entity speaking/acting. GM narration, GM-as-NPC-A, and GM-as-NPC-B must be distinguishable. Use stable opaque IDs; display names and aliases can change without changing identity. Record the display name used at the time, so later identity revelations do not spoil earlier exports.

**LOG-04:** An accepted message can contain multiple ordered segments, each with its own immutable ID and type. Segment at meaningful speaker/type boundaries; a GM paragraph containing narration plus two NPCs requires separate voice-addressable segments. Do not rely on line numbers, timestamps or visible character names as audio keys.

## Minimum export model

| Object | Required information |
| --- | --- |
| Campaign manifest | Export/schema version, campaign ID, rules/content versions, selected accepted-history revision, export audience, source cutoff. |
| Event | Opaque event ID, event type, causal/request references, scene/session/adventure IDs, relevant fictional time, authoritative ordering. |
| Message | Message ID, originating seat, communication mode, authorized audience, ordered segment IDs. |
| Segment | Segment ID, represented speaker/entity or narrator, segment kind, exact text, text revision/hash, ordering within message. |
| Action | Intention, acting entity, permitted targets, adjudication/status, associated rule/check and outcome IDs; hidden inputs excluded from restricted exports. |
| Roll | Roll/check IDs, authorized procedure, recorded result, visibility, follow-up choices; never expose unrevealed seed/state. |
| Correction | Superseded IDs, replacement IDs, reason category, selected accepted history and affected audio/text bindings. |
| Presentation cue | Optional visible location, map state reference, handout/portrait asset ID; no mandatory camera or video timeline. |
| Audio binding | Segment ID, matching text hash, supplied clip reference, optional clip in/out points, voice ID and take ID. |

Wall-clock capture timestamps may be retained in the private master archive for diagnostics. They are distinct from fictional time and must not automatically become pauses in a video. A twenty-minute typing gap is not twenty minutes of silence in the export's intended presentation.

## Example segment and external audio binding

The names and text below are original illustrative test data, not a proposed party or a published adventure excerpt.

```json
{
  "schema_version": 1,
  "event_id": "evt_8f26c7a2",
  "message_id": "msg_b0d74e11",
  "segment_id": "seg_971e90c4",
  "campaign_id": "camp_27ac9338",
  "scene_id": "scene_51cb22b7",
  "speaker_seat_id": "seat_f6c81a20",
  "speaker_entity_id": "entity_937caa05",
  "display_name_at_time": "Mira",
  "kind": "character_speech",
  "text": "Before we cross, I want to know who cut that rope.",
  "audience_scope_id": "aud_dae0b673",
  "fictional_time_ref": "time_72f4aa16",
  "supersedes_segment_id": null
}
```

```json
{
  "segment_id": "seg_971e90c4",
  "segment_text_sha256": "<computed SHA-256 of exact accepted segment text>",
  "clip_ref": "audio/mira_rope_take_02.wav",
  "clip_in_ms": 120,
  "clip_out_ms": 3240,
  "voice_id": "voice_mira",
  "take_id": "take_02"
}
```

The production format uses collision-resistant opaque identifiers and validates every reference. The example's shortened IDs are for readability. A binding is generated or supplied by the downstream repository; no existing audio is assumed.

**LOG-05:** Export canonical NDJSON/JSON plus a readable Markdown transcript. Include a segment/speaker manifest suitable for voice assignment. A minimal CSV index is useful but not a replacement for typed records.

**LOG-06:** Support a seat-perspective export and an owner-only export of enacted play across scenes. GM-only preparation is excluded from normal video exports. Export selection and later publication are separate owner actions; neither is automatic.

**LOG-07:** Keep all communication categories so downstream tooling can make either an actual-play video or a fiction-focused cut. Filtering table talk must not change the remaining segment IDs. Optional editorial text belongs in an external versioned overlay and does not rewrite campaign history.

**LOG-08:** A text correction creates a replacement segment, retaining the original in audit history. Existing audio bindings to the old text become stale and are explicitly reported. Re-exporting the same accepted history produces identical IDs, exact text and ordering.

**LOG-09:** Exported media/handout references inherit disclosure and redistribution restrictions. Private ownership of source PDFs does not automatically make every derived export suitable for public release.

## The transcript of a played scene

The owner decided on 23 December 2026 that what happened in a scene can be read outside the window, because the window shows only [one character's perspective](playing.md#each-characters-perspective).

One terminal command writes a scene that has ended as a readable document in the private data folder. It goes beat by beat and place by place, and marks who perceived each passage. Whispers, questions and the hidden parts of attempts are in it. The GM's unused preparation is not. The command refuses while the scene goes on, so that it cannot spoil a scene the owner has only left for now. A scene played before the table knew places has a transcript too, without them.

It is for the owner, and no agent that plays a seat is given it. The exports of LOG-05 and LOG-06, with their records and stable IDs, stay with G6.
