//! Host-side lifecycle state shared by package runtime adapters, independent of DEX and graphics providers.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Phase {
    New,
    Created,
    Running,
    Paused,
    Destroyed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Surface {
    pub width: u16,
    pub height: u16,
}
impl Surface {
    pub fn from_dimensions(width: u16, height: u16) -> Option<Self> {
        if !(1..=4096).contains(&width) || !(1..=4096).contains(&height) {
            return None;
        }
        Some(Self { width, height })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Touch {
    Down { x: u16, y: u16 },
    Move { x: u16, y: u16 },
    Up { x: u16, y: u16 },
}
impl Touch {
    fn inside(self, surface: Surface) -> bool {
        let (x,y) = match self {
            Self::Down { x,y } | Self::Move { x,y } | Self::Up { x,y } => (x,y),
        };
        x < surface.width && y < surface.height
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event {
    Create,
    Resume,
    Pause,
    Destroy,
    SurfaceChanged(Surface),
    Touch(Touch),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Effect {
    CreateActivity,
    ResumeActivity,
    PauseActivity { cancel_touch: bool },
    DestroyActivity,
    ChangeSurface { previous: Option<Surface>, current: Surface },
    ForwardTouch(Touch),
    IgnoreDuplicateSurface,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    Lifecycle,
    NoSurface,
    InvalidSurface,
    TouchOutsideSurface,
    TouchSequence,
    ResizeWithGesture,
}

#[derive(Debug)]
pub struct RuntimeSession {
    phase: Phase,
    surface: Option<Surface>,
    touch: bool,
}

impl Default for RuntimeSession {
    fn default() -> Self {
        Self { phase: Phase::New, surface: None, touch: false }
    }
}

impl RuntimeSession {
    pub fn phase(&self) -> Phase { self.phase }
    pub fn surface(&self) -> Option<Surface> { self.surface }
    pub fn touch_active(&self) -> bool { self.touch }

    /// Validates an event before exposing an effect to the selected runtime adapter.
    /// Rejected events never change state. No per-process transport or VM is assumed.
    pub fn apply(&mut self, event: Event) -> Result<Effect, Refusal> {
        match (self.phase, event) {
            (Phase::New, Event::Create) => {
                self.phase = Phase::Created;
                Ok(Effect::CreateActivity)
            }
            (Phase::Created | Phase::Paused, Event::Resume) => {
                self.phase = Phase::Running;
                Ok(Effect::ResumeActivity)
            }
            (Phase::Running, Event::Pause) => {
                self.phase = Phase::Paused;
                Ok(Effect::PauseActivity { cancel_touch: std::mem::take(&mut self.touch) })
            }
            (Phase::Paused | Phase::Created, Event::Destroy) => {
                self.phase = Phase::Destroyed;
                self.surface = None;
                Ok(Effect::DestroyActivity)
            }
            (Phase::Created | Phase::Running | Phase::Paused, Event::SurfaceChanged(current)) => {
                if Surface::from_dimensions(current.width, current.height).is_none() {
                    return Err(Refusal::InvalidSurface);
                }
                if self.surface == Some(current) {
                    return Ok(Effect::IgnoreDuplicateSurface);
                }
                if self.touch { return Err(Refusal::ResizeWithGesture); }
                let previous = self.surface.replace(current);
                Ok(Effect::ChangeSurface { previous, current })
            }
            (Phase::Running, Event::Touch(touch)) => {
                let surface = self.surface.ok_or(Refusal::NoSurface)?;
                if !touch.inside(surface) { return Err(Refusal::TouchOutsideSurface); }
                self.touch = match (self.touch, touch) {
                    (false, Touch::Down { .. }) | (true, Touch::Move { .. }) => true,
                    (true, Touch::Up { .. }) => false,
                    _ => return Err(Refusal::TouchSequence),
                };
                Ok(Effect::ForwardTouch(touch))
            }
            _ => Err(Refusal::Lifecycle),
        }
    }
}
