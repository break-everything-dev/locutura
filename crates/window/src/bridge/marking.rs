//! Showing Locutura where the text is.

use core::pin::Pin;

use cxx_qt::{CxxQtType as _, Threading as _};
use cxx_qt_lib::{QString, QVariant};
use locutura_core::Areas;
use locutura_protocol::{Answer, Request};
use serde::Serialize;

use super::shows_a_view;
use crate::hub::{Hub, hub};
use crate::model::marking::{Edges, Frame, Frames, Preview, Which, found};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QVariant, view, READ, NOTIFY)]
        #[qproperty(QString, picture, READ, NOTIFY)]
        type Marking = super::MarkingRust;

        /// The frames are in use.
        #[qsignal]
        fn accepted(self: Pin<&mut Marking>);

        /// Takes a picture of the game, no wider than this many pixels, and shows the frames that there are.
        /// If there are none, looks for them.
        #[qinvokable]
        fn open(self: Pin<&mut Marking>, widest: i32);
        /// Takes another picture and leaves the frames alone.
        #[qinvokable]
        #[cxx_name = "newPicture"]
        fn new_picture(self: Pin<&mut Marking>, widest: i32);
        /// Has the reader look for the text box and the name.
        #[qinvokable]
        fn find(self: Pin<&mut Marking>);
        /// Works on the frame around the `text` or the `name` from now on, and makes one for those who work
        /// with the keyboard if `make` is set.
        #[qinvokable]
        fn choose(self: Pin<&mut Marking>, which: &QString, make: bool);
        /// Draws the current frame between two corners.
        #[qinvokable]
        fn draw(self: Pin<&mut Marking>, x: f64, y: f64, to_x: f64, to_y: f64);
        /// The mouse button was let go after drawing.
        #[qinvokable]
        fn drawn(self: Pin<&mut Marking>);
        /// Moves a frame.
        #[qinvokable]
        fn shift(self: Pin<&mut Marking>, which: &QString, across: f64, down: f64);
        /// Moves edges of a frame: -1 for the left or upper one, 1 for the right or lower one, 0 for none.
        #[qinvokable]
        fn stretch(
            self: Pin<&mut Marking>,
            which: &QString,
            edge_x: i32,
            edge_y: i32,
            across: f64,
            down: f64,
        );
        /// Has the frames read, once a movement is over.
        #[qinvokable]
        #[cxx_name = "readFrames"]
        fn read_frames(self: Pin<&mut Marking>);
        /// The game shows no names, or none in a fixed place.
        #[qinvokable]
        #[cxx_name = "withoutName"]
        fn without_name(self: Pin<&mut Marking>);
        /// Uses the frames from now on. `accepted` follows.
        #[qinvokable]
        fn accept(self: Pin<&mut Marking>);
    }

    impl cxx_qt::Initialize for Marking {}
    impl cxx_qt::Threading for Marking {}
}

/// Where the text is.
#[derive(Default)]
pub struct MarkingRust {
    view: QVariant,
    shown: Option<View>,
    /// As an address that an `Image` understands. Empty as long as there is none.
    picture: QString,
    frames: Frames,
    preview: Preview,
    advice: String,
    trouble: String,
    searching: bool,
    place: Option<Place>,
    placed: bool,
    /// Counts what has been asked for, so that an old answer is not taken for the new one.
    question: u64,
}

/// What the page shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct View {
    question: &'static str,
    text: Frame,
    name: Frame,
    active: &'static str,
    preview: Preview,
    advice: String,
    trouble: String,
    searching: bool,
    can_accept: bool,
    /// Where the game is, if the system says so.
    place: Option<Place>,
    /// Whether that is settled, one way or the other.
    placed: bool,
}

/// Where the game is on the screen, in the pixels of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
struct Place {
    left: i32,
    top: i32,
    width: u32,
    height: u32,
}

const HOW_TO: &str = "Draw a frame around the words that the game types, and a second one around the name.";

shows_a_view!(qobject::Marking);

impl qobject::Marking {
    fn current(&self) -> View {
        View {
            question: if self.frames.text.is_some() { "Is this the text box?" } else { "Where is the text?" },
            text: self.frames.frame(Which::Text),
            name: self.frames.frame(Which::Name),
            active: match self.frames.active {
                Which::Text => "text",
                Which::Name => "name",
            },
            preview: self.preview.clone(),
            advice: self.advice.clone(),
            trouble: self.trouble.clone(),
            searching: self.searching,
            can_accept: self.frames.text.is_some(),
            place: self.place,
            placed: self.placed,
        }
    }

    /// Asks the reader and comes back with the answer, if the page is still there.
    fn ask(
        &self,
        request: Request,
        then: impl FnOnce(Pin<&mut Self>, Result<Answer, String>) + Send + 'static,
    ) {
        let thread = self.qt_thread();
        hub().ask(request, move |_: &Hub, answer| {
            let _ = thread.queue(move |mut marking| {
                then(marking.as_mut(), answer);
                marking.renew();
            });
        });
    }

    fn open(mut self: Pin<&mut Self>, widest: i32) {
        let areas = hub().known().playing().map(|profile| profile.areas).unwrap_or_default();
        {
            let mut fields = self.as_mut().rust_mut();
            fields.frames = Frames::of(areas);
            HOW_TO.clone_into(&mut fields.advice);
        }
        self.ask(Request::Place, |marking, answer| {
            // Without an answer the picture is shown in a window of its own, which works everywhere.
            let mut fields = marking.rust_mut();
            fields.placed = true;
            if let Ok(Answer::Place { left, top, width, height }) = answer {
                fields.place = Some(Place { left, top, width, height });
            }
        });
        self.as_mut().new_picture(widest);
        if areas.text.is_none() {
            self.find();
        }
    }

    fn new_picture(mut self: Pin<&mut Self>, widest: i32) {
        self.as_mut().rust_mut().trouble.clear();
        let widest = u32::try_from(widest).unwrap_or(1920).max(320);
        self.ask(Request::Picture { widest }, |mut marking, answer| match answer {
            Ok(Answer::Picture { png }) => {
                marking.as_mut().rust_mut().picture = QString::from(&format!("data:image/png;base64,{png}"));
                marking.picture_changed();
            }
            Ok(_) => {}
            Err(why) => marking.rust_mut().trouble = why,
        });
        self.read_frames();
    }

    fn find(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().searching = true;
        self.ask(Request::FindAreas, |mut marking, answer| {
            marking.as_mut().rust_mut().searching = false;
            match answer {
                Ok(Answer::Areas { areas, confidence }) => {
                    let mut fields = marking.as_mut().rust_mut();
                    found(&areas, confidence).clone_into(&mut fields.advice);
                    if areas.text.is_some() {
                        fields.frames = Frames::of(areas);
                    }
                    marking.read_frames();
                }
                Ok(_) => {}
                Err(why) => marking.rust_mut().trouble = why,
            }
        });
        self.renew();
    }

    /// Changes the frames and shows it.
    fn change(mut self: Pin<&mut Self>, change: impl FnOnce(&mut Frames)) {
        change(&mut self.as_mut().rust_mut().frames);
        self.renew();
    }

    fn choose(mut self: Pin<&mut Self>, which: &QString, make: bool) {
        self.as_mut().change(|frames| {
            frames.active = Which::named(&which.to_string());
            if make {
                frames.place();
            }
        });
        if make {
            self.read_frames();
        }
    }

    fn draw(self: Pin<&mut Self>, x: f64, y: f64, to_x: f64, to_y: f64) {
        self.change(|frames| frames.draw((x as f32, y as f32), (to_x as f32, to_y as f32)));
    }

    fn drawn(mut self: Pin<&mut Self>) {
        self.as_mut().change(Frames::drawn);
        self.read_frames();
    }

    fn shift(self: Pin<&mut Self>, which: &QString, across: f64, down: f64) {
        let which = Which::named(&which.to_string());
        self.change(|frames| frames.shift(which, across as f32, down as f32));
    }

    fn stretch(self: Pin<&mut Self>, which: &QString, edge_x: i32, edge_y: i32, across: f64, down: f64) {
        let which = Which::named(&which.to_string());
        let edges = Edges { across: edge_x.signum() as i8, down: edge_y.signum() as i8 };
        self.change(|frames| frames.stretch(which, edges, across as f32, down as f32));
    }

    fn read_frames(mut self: Pin<&mut Self>) {
        let frames = self.frames;
        let mut fields = self.as_mut().rust_mut();
        fields.question += 1;
        let question = fields.question;
        if frames.text.is_none() {
            fields.preview = Preview::default();
            return self.renew();
        }
        fields.preview = Preview::looking();
        self.ask(Request::TryAreas { areas: frames.areas() }, move |marking, answer| {
            if marking.question != question {
                return;
            }
            let mut fields = marking.rust_mut();
            match answer {
                Ok(Answer::Read { text, name }) => {
                    fields.preview = Preview::of(&text, name.as_deref(), frames.name.is_some());
                }
                Ok(_) => {}
                Err(why) => {
                    fields.preview = Preview::default();
                    fields.trouble = why;
                }
            }
        });
        self.renew();
    }

    fn without_name(mut self: Pin<&mut Self>) {
        self.as_mut().change(Frames::without_name);
        self.read_frames();
    }

    fn accept(self: Pin<&mut Self>) {
        let areas: Areas = self.frames.areas();
        self.ask(Request::SetAreas { areas }, |marking, answer| match answer {
            Ok(_) => marking.accepted(),
            Err(why) => marking.rust_mut().trouble = why,
        });
    }
}
