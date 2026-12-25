//! Somebody who has connected to the reader, and what they are waiting for.

use std::fmt::Display;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use crossbeam_channel::{Receiver, Sender, bounded};
use locutura_protocol::{Answer, News, Reply};

/// So many lines may wait for a client. One that leaves more lying about has stopped listening.
const WAITING: usize = 256;

/// What the thread that writes to a client is given.
#[derive(Debug, Clone, PartialEq)]
pub enum Outgoing {
    /// A line for the client.
    Reply(Reply),
    /// There will be no more. Close the line when everything before has been delivered.
    End,
}

/// The way to a client. Sending never waits.
#[derive(Debug, Clone)]
pub struct Client {
    outbox: Sender<Outgoing>,
    lost: Arc<AtomicBool>,
}

impl Client {
    /// A client, and what is sent to it.
    pub fn new() -> (Self, Receiver<Outgoing>) {
        let (outbox, lines) = bounded(WAITING);
        (Self { outbox, lost: Arc::default() }, lines)
    }

    /// Whether it has gone or does not listen any more.
    pub fn is_lost(&self) -> bool {
        self.lost.load(Relaxed)
    }

    /// It has gone. Nothing is sent to it any more.
    pub fn give_up(&self) {
        self.lost.store(true, Relaxed);
    }

    /// Lets it have what is waiting for it, and then closes the line.
    pub fn end(&self) {
        // If there is no room, it does not listen and will not miss anything.
        let _ = self.outbox.try_send(Outgoing::End);
    }

    /// Tells it something that it has not asked for.
    pub fn tell(&self, news: News) {
        self.send(Reply::News { news: Box::new(news) });
    }

    fn send(&self, reply: Reply) {
        if !self.is_lost() && self.outbox.try_send(Outgoing::Reply(reply)).is_err() {
            self.give_up();
        }
    }
}

/// Two are the same if they lead to the same client.
impl PartialEq for Client {
    fn eq(&self, other: &Self) -> bool {
        self.outbox.same_channel(&other.outbox)
    }
}

/// A question that somebody waits on. It is answered in any case: whoever drops it says that nothing came
/// of it.
#[derive(Debug)]
pub struct Question {
    client: Client,
    id: u64,
    open: bool,
}

impl Question {
    /// The question with that number.
    pub fn new(client: Client, id: u64) -> Self {
        Self { client, id, open: true }
    }

    /// Who has asked.
    pub const fn client(&self) -> &Client {
        &self.client
    }

    /// It worked.
    pub fn answer(mut self, answer: Answer) {
        self.open = false;
        self.client.send(Reply::Ok { id: self.id, ok: Box::new(answer) });
    }

    /// It worked and there is nothing more to say.
    pub fn done(self) {
        self.answer(Answer::Done);
    }

    /// It did not work. `why` is one or more sentences for people.
    pub fn fail(mut self, why: impl Display) {
        self.refuse(&why);
    }

    /// Either of them.
    pub fn settle<E: Display>(self, result: Result<Answer, E>) {
        match result {
            Ok(answer) => self.answer(answer),
            Err(why) => self.fail(why),
        }
    }

    fn refuse(&mut self, why: &impl Display) {
        self.open = false;
        self.client.send(Reply::Failed { id: self.id, failed: why.to_string() });
    }
}

impl Drop for Question {
    fn drop(&mut self) {
        if self.open {
            self.refuse(
                &"Nothing came of it, because something else was asked for in the meantime. Try again.",
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_that_is_forgotten_is_answered() {
        let (client, lines) = Client::new();
        drop(Question::new(client, 3));
        assert!(matches!(lines.try_recv(), Ok(Outgoing::Reply(Reply::Failed { id: 3, .. }))));
        assert!(lines.is_empty());
    }

    #[test]
    fn who_does_not_listen_is_given_up() {
        let (client, lines) = Client::new();
        for _ in 0..WAITING {
            client.tell(News::TogglePanel);
        }
        assert!(!client.is_lost());
        client.tell(News::TogglePanel);
        assert!(client.is_lost());
        assert_eq!(lines.len(), WAITING);
    }
}
