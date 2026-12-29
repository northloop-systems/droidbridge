use droidbridge::runtime_session::{Effect, Event, Phase, Refusal, RuntimeSession, Surface, Touch};

#[test]
fn activity_transitions_are_atomic_and_destroy_retires_its_surface() {
    let mut session = RuntimeSession::default();
    let initial = Surface { width: 32, height: 24 };
    let resized = Surface { width: 40, height: 30 };
    let edge = Touch::Down { x: 32, y: 10 };
    let down = Touch::Down { x: 5, y: 10 };
    let motion = Touch::Move { x: 16, y: 7 };
    assert_eq!(session.apply(Event::Resume), Err(Refusal::Lifecycle));
    assert_eq!(session.apply(Event::Create), Ok(Effect::CreateActivity));
    assert_eq!(session.apply(Event::Resume), Ok(Effect::ResumeActivity));
    assert_eq!(session.apply(Event::Touch(down)), Err(Refusal::NoSurface));
    assert_eq!(session.apply(Event::SurfaceChanged(initial)), Ok(Effect::ChangeSurface { previous: None, current: initial }));
    assert_eq!(session.apply(Event::Touch(edge)), Err(Refusal::TouchOutsideSurface));
    assert_eq!(session.apply(Event::Touch(motion)), Err(Refusal::TouchSequence));
    assert_eq!(session.apply(Event::Touch(down)), Ok(Effect::ForwardTouch(down)));
    assert_eq!(session.apply(Event::SurfaceChanged(resized)), Err(Refusal::ResizeWithGesture));
    assert_eq!(session.surface(), Some(initial));
    assert_eq!(session.apply(Event::Touch(motion)), Ok(Effect::ForwardTouch(motion)));
    assert_eq!(session.apply(Event::Pause), Ok(Effect::PauseActivity { cancel_touch: true }));
    assert_eq!(session.apply(Event::Touch(motion)), Err(Refusal::Lifecycle));
    assert!(!session.touch_active());
    assert_eq!(session.apply(Event::SurfaceChanged(resized)), Ok(Effect::ChangeSurface { previous: Some(initial), current: resized }));
    assert_eq!(session.apply(Event::Resume), Ok(Effect::ResumeActivity));
    assert_eq!(session.apply(Event::SurfaceChanged(resized)), Ok(Effect::IgnoreDuplicateSurface));
    assert_eq!(session.apply(Event::Destroy), Err(Refusal::Lifecycle));
    assert_eq!(session.apply(Event::Pause), Ok(Effect::PauseActivity { cancel_touch: false }));
    assert_eq!(session.apply(Event::Destroy), Ok(Effect::DestroyActivity));
    assert_eq!(session.phase(), Phase::Destroyed);
    assert_eq!(session.surface(), None);
    assert_eq!(session.apply(Event::Create), Err(Refusal::Lifecycle));
}

#[test]
fn impossible_sizes_and_touches_are_refused() {
    let mut session = RuntimeSession::default();
    for (width, height) in [(0, 1), (1, 0), (4097, 1), (1, 4097)] { assert!(Surface::from_dimensions(width, height).is_none()); }
    assert_eq!(session.apply(Event::Resume), Err(Refusal::Lifecycle));
    session.apply(Event::Create).unwrap();
    session.apply(Event::Resume).unwrap();
    assert_eq!(session.apply(Event::SurfaceChanged(Surface { width: 0, height: 5 })), Err(Refusal::InvalidSurface));
    assert_eq!(session.apply(Event::Touch(Touch::Down { x: 0, y: 0 })), Err(Refusal::NoSurface));
    session.apply(Event::SurfaceChanged(Surface { width: 5, height: 5 })).unwrap();
    assert_eq!(session.apply(Event::Touch(Touch::Up { x: 0, y: 0 })), Err(Refusal::TouchSequence));
    session.apply(Event::Touch(Touch::Down { x: 4, y: 4 })).unwrap();
    session.apply(Event::Touch(Touch::Up { x: 0, y: 0 })).unwrap();
    assert!(!session.touch_active() && session.surface().is_some() && session.phase() == Phase::Running);
}
