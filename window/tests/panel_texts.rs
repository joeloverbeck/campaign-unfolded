//! How the window's tests read the sitting panel's words from a settled response,
//! `agent_seat::panel_texts`. A response that lays out no table fails naming it, where a
//! reading of no words would let a check that no seat is named pass on a panel it never saw
//! (#137).

mod agent_seat;

use agent_seat::panel_texts;
use serde_json::json;

#[test]
fn the_panel_s_words_are_read_in_order_and_a_layout_with_no_panel_shows_none() {
    let showing = json!({"observation": {}, "table": {"sitting": {
        "panel": {"texts": ["Garrow Teague is taking their seat", "You can read and write meanwhile."]},
        "acts": []}}});
    assert_eq!(
        panel_texts(&showing),
        [
            "Garrow Teague is taking their seat",
            "You can read and write meanwhile."
        ]
    );
    let hidden = json!({"observation": {}, "table": {"sitting": {"panel": null, "acts": []}}});
    assert_eq!(panel_texts(&hidden), Vec::<String>::new());
}

#[test]
#[should_panic(expected = "The response lays out no table")]
fn a_response_that_lays_out_no_table_fails() {
    // What `until` passed its closure before #137: the observation alone.
    panel_texts(&json!({"rail": [], "stream": []}));
}
