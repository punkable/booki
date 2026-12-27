//! What the rest of Booki tells the bar, each thing with a type of its own: what
//! is sent is what is read, or it does not build.
use super::card::{Agent, Kept};
use super::cards::{Coding, Copied, Device, Load, Media, Wifi};
use super::skin::World;
use super::tiles::{Guess, Open};
use crate::capture_use::CaptureUse;
use crate::partners::Dictation;
use crate::plugin_tools::{AppUpdate, DownloadEvent};
use crate::watch::screen::{Scene, Screen};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub(crate) enum News {
    /// What is playing; none when nothing is.
    Media(Option<Media>),
    Volume(f32, bool),
    /// What sounds is louder, or quieter.
    Beat,
    /// The battery of the PC, and whether it charges; none without one.
    Battery(Option<(f32, bool)>),
    Quiet(bool),
    Trash(u32),
    Load(Load),
    Devices(Vec<Device>),
    Coding(Coding),
    /// The agent at work; none when it stops.
    Agent(Option<Agent>),
    /// The updates of the apps; none when they cannot be read here.
    Updates(Option<Vec<AppUpdate>>),
    Copied(Copied),
    Wifi(Wifi),
    /// Whether it is on; none without Bluetooth.
    Bluetooth(Option<bool>),
    /// The last messages of the chats; none can be read without permission.
    Chats(super::chats::Chats),
    /// The last mail, or why there is none to see.
    Mail(Result<Vec<crate::kin::post::Thread>, crate::kin::post::Why>),
    Open(Open),
    Attention(Vec<isize>),
    Unread(BTreeMap<String, usize>),
    /// The app that usually comes next; none when it is not known.
    Guess(Option<Guess>),
    Capture(CaptureUse),
    /// What Hex is at.
    Dictation(Dictation),
    World(Box<World>),
    Scene(Scene),
    /// A capture of the screen is being made.
    Still(bool),
    /// The notch: what is in front, how much of the screen it takes, the
    /// pointer by it, files left on it and a download.
    Place(&'static str),
    Screen(Screen),
    Near(bool),
    Tray(Vec<Kept>),
    Download(DownloadEvent),
    /// The profile of the lights that was put on last.
    Lights(String),
}
