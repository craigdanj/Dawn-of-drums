//! The audio device, MIDI inputs and the kit that plays through them, on an
//! Ichos standalone [`Session`].
use crate::{
    content::Content,
    engine::{Control, DrumProcessor},
    model::Project,
    plugin::{IronRoomPlugin, Rack},
    Result,
};
use ichos::standalone::{Session, SessionState};
use std::sync::{mpsc, Arc};

type Built = std::result::Result<(DrumProcessor, Control), String>;

pub struct Audio {
    session: Session<IronRoomPlugin>,
    rack: Rack,
    /// The playing kit's control: schedules, auditions, meters.
    pub control: Option<Control>,
    building: Option<mpsc::Receiver<Built>>,
}

impl Default for Audio {
    fn default() -> Self {
        Self::new()
    }
}

impl Audio {
    /// Nothing plays until [`Audio::start`].
    pub fn new() -> Self {
        let (plugin, rack) = IronRoomPlugin::new();
        Self {
            session: Session::new(plugin),
            rack,
            control: None,
            building: None,
        }
    }

    pub fn devices() -> Vec<String> {
        Session::<IronRoomPlugin>::output_devices()
    }

    pub fn midi_inputs() -> Vec<String> {
        Session::<IronRoomPlugin>::midi_inputs()
    }

    /// Opens the output device named `device`, or the system default.
    /// Returns a status line: the device and its rate.
    pub fn start(&mut self, device: Option<&str>) -> Result<String> {
        self.session.start(device).map_err(|e| e.to_string())?;
        Ok(self.describe())
    }

    pub fn stop(&mut self) {
        self.session.stop();
    }

    pub fn is_live(&self) -> bool {
        matches!(self.session.state(), SessionState::Live { .. })
    }

    /// The device and rate, or why there's no sound.
    pub fn describe(&self) -> String {
        match self.session.state() {
            SessionState::Live {
                device,
                sample_rate,
            } => format!("{device} · {sample_rate} Hz"),
            SessionState::Preview { sample_rate } => {
                format!("No device · preview at {sample_rate} Hz")
            }
            SessionState::Stopped => "Audio stopped".into(),
        }
    }

    /// Connects only `port` (by name), or no MIDI input.
    pub fn connect_midi(&mut self, port: Option<&str>) -> Result<()> {
        let ports: Vec<String> = port.into_iter().map(str::to_string).collect();
        match self.session.connect_midi(&ports).first() {
            Some((name, e)) => Err(format!("{name}: {e}").into()),
            None => Ok(()),
        }
    }

    /// Builds a kit for `project` on a worker thread; [`Audio::poll`]
    /// installs it when it's ready. Ignored while one is building.
    pub fn rebuild(&mut self, content: Arc<Content>, project: Project) -> bool {
        if self.building.is_some() {
            return false;
        }
        let format = self.rack.format.clone();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let built = (|| {
                let (rate, block) = format.get().ok_or("Audio isn't running")?;
                let (mut kit, control) = DrumProcessor::new(content, &project)?;
                kit.prepare(rate, block)?;
                Ok::<_, crate::BoxError>((kit, control))
            })();
            let _ = tx.send(built.map_err(|e| e.to_string()));
        });
        self.building = Some(rx);
        true
    }

    pub fn is_building(&self) -> bool {
        self.building.is_some()
    }

    /// Installs a finished kit. `Some(Ok)` when one went in, `Some(Err)`
    /// when building failed, `None` while still building or idle.
    pub fn poll(&mut self) -> Option<std::result::Result<(), String>> {
        self.rack.collect();
        let built = self.building.as_ref()?.try_recv().ok()?;
        self.building = None;
        Some(built.and_then(|(kit, control)| {
            self.rack
                .install(Box::new(kit))
                .map_err(|_| "Audio is busy; try again".to_string())?;
            self.control = Some(control);
            Ok(())
        }))
    }
}
