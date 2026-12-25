//! What is on its way from an order to the ear.

use std::time::Duration;

use crossbeam_channel::Sender;
use locutura_audio::Feed;
use locutura_core::{Kind, Moment, Speaker, Ticket, Utterance, VoiceChoice};

use crate::voice::{Speaking, VoiceOrder};

/// Silence after a sentence, after a comma and where only a breath is taken, at the pace 1. It becomes
/// shorter with the pace, like everything that is heard.
const SENTENCE: Duration = Duration::from_millis(300);
const DASH: Duration = Duration::from_millis(220);
const COMMA: Duration = Duration::from_millis(120);
const BREATH: Duration = Duration::from_millis(80);
/// As much again before somebody else speaks, if they do not begin after a silence anyway.
const ANOTHER: Duration = Duration::from_millis(160);
/// How loud a thought is.
const THOUGHT: f32 = 0.72;

/// Something that was ordered and has not been heard to its end.
#[derive(Debug, Clone)]
pub struct Open {
    /// Its number for voice and loudspeaker.
    pub tag: u64,
    /// The order. Nothing for something that is said only to hear a voice.
    pub ticket: Option<Ticket>,
    /// What is said.
    pub utterance: Utterance,
    /// Who says it, if that has to be a certain voice.
    voice: Option<VoiceChoice>,
    before: Duration,
    /// Whether the voice knows about it.
    sent: bool,
    /// Whether it is being heard.
    pub begun: bool,
    /// How long it is, once that is known.
    pub length: Option<Duration>,
    /// When the picture was taken that this is measured from, if somebody waits for it.
    pub since: Option<Moment>,
}

/// Everything that is on its way from the desk to the ear.
pub struct Mouth {
    voice: Sender<VoiceOrder>,
    feed: Option<Feed>,
    open: Vec<Open>,
    tags: u64,
    last_speaker: Option<Speaker>,
}

impl Mouth {
    /// A mouth without a loudspeaker.
    pub const fn new(voice: Sender<VoiceOrder>) -> Self {
        Self { voice, feed: None, open: Vec::new(), tags: 0, last_speaker: None }
    }

    /// Where the sound goes, if anywhere.
    pub const fn feed(&self) -> Option<&Feed> {
        self.feed.as_ref()
    }

    /// Whether nothing has been ordered that has not been said.
    pub const fn is_empty(&self) -> bool {
        self.open.is_empty()
    }

    /// What is being heard, if anything.
    pub fn being_heard(&self) -> Option<&Open> {
        self.open.iter().find(|open| open.begun)
    }

    /// Another way to the loudspeaker. Whatever has not been heard to its end is said again from its
    /// beginning.
    pub fn connect(&mut self, feed: Option<Feed>) {
        self.feed = feed;
        for open in &mut self.open {
            self.tags += 1;
            (open.tag, open.sent, open.begun, open.since) = (self.tags, false, false, None);
        }
    }

    /// Orders something. `since` is when its last letter was seen, if the player waits for it now.
    pub fn say(&mut self, ticket: Ticket, utterance: Utterance, since: Option<Moment>) {
        let changes = self.last_speaker.as_ref().is_some_and(|last| *last != utterance.speaker);
        let before = if changes && !self.open.is_empty() { ANOTHER } else { Duration::ZERO };
        self.last_speaker = Some(utterance.speaker.clone());
        self.push(Some(ticket), utterance, None, before, since);
    }

    /// Orders something in a certain voice, to hear what it is like.
    pub fn try_out(&mut self, utterance: Utterance, voice: VoiceChoice) {
        self.cut_where(|open| open.ticket.is_none());
        self.push(None, utterance, Some(voice), Duration::ZERO, None);
    }

    fn push(
        &mut self,
        ticket: Option<Ticket>,
        utterance: Utterance,
        voice: Option<VoiceChoice>,
        before: Duration,
        since: Option<Moment>,
    ) {
        self.tags += 1;
        self.open.push(Open {
            tag: self.tags,
            ticket,
            utterance,
            voice,
            before,
            sent: false,
            begun: false,
            length: None,
            since,
        });
    }

    /// Hands to the voice what it does not have yet, as soon as `voice_of` knows who speaks.
    pub fn send(&mut self, voice_of: impl Fn(&Speaker) -> Option<VoiceChoice>) {
        let Some(feed) = &self.feed else { return };
        for open in self.open.iter_mut().filter(|open| !open.sent) {
            let Some(voice) = open.voice.clone().or_else(|| voice_of(&open.utterance.speaker)) else {
                return;
            };
            open.sent = true;
            // If the voice has gone, the program is about to end.
            let _ = self.voice.send(VoiceOrder::Say(Speaking {
                tag: open.tag,
                text: open.utterance.text.clone(),
                voice,
                ends_sentence: open.utterance.ends_sentence,
                gain: if open.utterance.kind == Kind::Thought { THOUGHT } else { 1.0 },
                before: open.before,
                after: pause_after(&open.utterance),
                feed: feed.clone(),
            }));
        }
    }

    /// Forgets an order, whether it is being heard or not.
    pub fn cut(&mut self, ticket: Ticket) {
        self.cut_where(|open| open.ticket == Some(ticket));
    }

    /// Forgets everything.
    pub fn hush(&mut self) {
        self.cut_where(|_| true);
        self.last_speaker = None;
    }

    fn cut_where(&mut self, concerns: impl Fn(&Open) -> bool) {
        let feed = self.feed.as_ref();
        self.open.retain(|open| {
            let cut = concerns(open);
            if cut && open.sent {
                feed.inspect(|feed| feed.cut(open.tag));
            }
            !cut
        });
    }

    /// Its first sound has just been heard.
    pub fn begin(&mut self, tag: u64) -> Option<&Open> {
        let open = self.open.iter_mut().find(|open| open.tag == tag)?;
        open.begun = true;
        Some(open)
    }

    /// It is known to be this long.
    pub fn lasts(&mut self, tag: u64, length: Duration) -> Option<Ticket> {
        let open = self.open.iter_mut().find(|open| open.tag == tag)?;
        open.length = Some(length);
        open.ticket
    }

    /// It has been heard to its end, or could not be said.
    pub fn end(&mut self, tag: u64) -> Option<Open> {
        let place = self.open.iter().position(|open| open.tag == tag)?;
        Some(self.open.remove(place))
    }

    /// What is being heard at this moment, and how much of it has been.
    pub fn progress(&self) -> Option<(&Open, Duration)> {
        let (tag, heard) = self.feed.as_ref()?.heard()?;
        let open = self.open.iter().find(|open| open.tag == tag)?;
        Some((open, heard.saturating_sub(open.before)))
    }
}

/// The silence that belongs behind it.
fn pause_after(utterance: &Utterance) -> Duration {
    if utterance.ends_sentence {
        return SENTENCE;
    }
    let text = utterance.text.trim_end_matches(['"', '”', '’', '»', '」', '』', ')']);
    match text.chars().next_back() {
        Some('—' | '–' | '-' | '…' | '.') => DASH,
        Some(',' | ';' | ':' | '、' | '，') => COMMA,
        _ => BREATH,
    }
}

#[cfg(test)]
mod tests {
    use crossbeam_channel::{Receiver, unbounded};
    use locutura_core::{CharacterId, PassageId};

    use super::*;

    fn mouth() -> (Mouth, Receiver<VoiceOrder>) {
        let (voice, orders) = unbounded();
        let mut mouth = Mouth::new(voice);
        mouth.connect(Some(locutura_audio::mixer(48_000, unbounded().0).0));
        (mouth, orders)
    }

    fn utterance(who: Option<&str>, text: &str, ends_sentence: bool) -> Utterance {
        let speaker = who.map_or(Speaker::Narrator, |who| Speaker::Character(CharacterId(who.into())));
        Utterance { passage: PassageId(1), speaker, kind: Kind::Dialogue, text: text.into(), ends_sentence }
    }

    /// Gives everybody the same voice.
    fn send(mouth: &mut Mouth) {
        let (engine, voice) = ("harp".to_owned(), "ada".to_owned());
        let choice = VoiceChoice { engine, voice, shift: 0.0, pace: 1.0, chosen_by_player: false };
        mouth.send(|_| Some(choice.clone()));
    }

    fn said(orders: &Receiver<VoiceOrder>) -> Vec<Speaking> {
        let is_say = |order| if let VoiceOrder::Say(speaking) = order { Some(speaking) } else { None };
        orders.try_iter().filter_map(is_say).collect()
    }

    #[test]
    fn pauses_follow_the_text() {
        let after = |text, ends| pause_after(&utterance(None, text, ends)).as_millis();
        assert_eq!(after("He left.", true), 300);
        assert_eq!(after("Well, my dear,", false), 120);
        assert_eq!(after("“But I…”", false), 220);
        assert_eq!(after("the walls of their houses", false), 80);
    }

    #[test]
    fn whoever_takes_over_waits_a_moment() {
        let (mut mouth, orders) = mouth();
        mouth.say(Ticket(1), utterance(Some("ada"), "Yes?", true), None);
        mouth.say(Ticket(2), utterance(Some("ben"), "No.", true), None);
        mouth.say(Ticket(3), utterance(Some("ben"), "Never.", true), None);
        send(&mut mouth);
        let before: Vec<_> = said(&orders).iter().map(|speaking| speaking.before.as_millis()).collect();
        assert_eq!(before, [0, 160, 0]);
    }

    #[test]
    fn what_was_not_heard_is_said_again_on_another_loudspeaker() {
        let (mut mouth, orders) = mouth();
        mouth.say(Ticket(1), utterance(None, "One.", true), None);
        mouth.say(Ticket(2), utterance(None, "Two.", true), None);
        send(&mut mouth);
        let first = said(&orders);
        mouth.end(first[0].tag);
        mouth.connect(None);
        send(&mut mouth);
        assert!(said(&orders).is_empty(), "there is nothing to say it on");
        mouth.connect(Some(locutura_audio::mixer(44_100, unbounded().0).0));
        send(&mut mouth);
        let again = said(&orders);
        assert_eq!(again.len(), 1);
        assert_eq!(again[0].text, "Two.");
        assert!(again[0].tag > first[1].tag, "reports about the first try must not be mistaken for it");
    }

    #[test]
    fn nothing_is_sent_before_there_is_a_voice() {
        let (mut mouth, orders) = mouth();
        mouth.say(Ticket(1), utterance(None, "One.", true), None);
        mouth.send(|_| None);
        assert!(said(&orders).is_empty());
        mouth.cut(Ticket(1));
        send(&mut mouth);
        assert!(said(&orders).is_empty() && mouth.is_empty());
    }
}
