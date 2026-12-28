//! Desktop controls for Among Us. The Android build contains the PC keyboard
//! controls, but replaces that input mode with the on-screen joystick when it
//! loads settings on a phone. Select it once after loading; a later choice in
//! the game's own settings menu stands.
use super::{diag_text, inspect::export, Handle};
use core::{ffi::{c_char, CStr}, ptr};

/// ControlTypes.Keyboard. The values below it are the two touch joysticks.
const KEYBOARD: i32 = 2;

type Get = unsafe extern "C" fn(Handle) -> Handle;
type Member = unsafe extern "C" fn(Handle, *const c_char) -> Handle;
type Invoke = unsafe extern "C" fn(Handle, Handle, *const Handle, *mut Handle) -> Handle;
macro_rules! api { ($name:expr, $type:ty) => {{
    let f = export($name);
    if f.is_null() { return None; }
    core::mem::transmute::<Handle, $type>(f)
}}; }

/// Address of a named instance field.
unsafe fn field(object: Handle, name: &CStr) -> Option<*mut u8> {
    if object.is_null() { return None; }
    let field = api!(c"il2cpp_class_get_field_from_name", Member)(api!(c"il2cpp_object_get_class", Get)(object), name.as_ptr());
    if field.is_null() { return None; }
    Some(object.cast::<u8>().add(api!(c"il2cpp_field_get_offset", unsafe extern "C" fn(Handle) -> usize)(field)))
}
/// A class of the game's own code.
unsafe fn class(namespace: &CStr, name: &CStr) -> Option<Handle> { class_in(c"Assembly-CSharp.dll", namespace, name) }
unsafe fn class_in(assembly: &CStr, namespace: &CStr, name: &CStr) -> Option<Handle> {
    let mut count = 0usize;
    let assemblies = api!(c"il2cpp_domain_get_assemblies", unsafe extern "C" fn(Handle, *mut usize) -> *const Handle)(
        api!(c"il2cpp_domain_get", unsafe extern "C" fn() -> Handle)(), &mut count);
    (0..count).find_map(|i| {
        let image = api!(c"il2cpp_assembly_get_image", Get)(*assemblies.add(i));
        let file = api!(c"il2cpp_image_get_name", unsafe extern "C" fn(Handle) -> *const c_char)(image);
        if CStr::from_ptr(file) != assembly { return None; }
        let class = api!(c"il2cpp_class_from_name", unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> Handle)(
            image, namespace.as_ptr(), name.as_ptr());
        (!class.is_null()).then_some(class)
    })
}
/// Call a method with reference arguments; `object` is null for a static one.
/// Returns its result, or None if it is missing or threw.
unsafe fn call_with(class: Handle, object: Handle, name: &CStr, args: &[Handle]) -> Option<Handle> {
    let method = api!(c"il2cpp_class_get_method_from_name", unsafe extern "C" fn(Handle, *const c_char, i32) -> Handle)(class, name.as_ptr(), args.len() as i32);
    if method.is_null() { return None; }
    let mut error = ptr::null_mut();
    let result = api!(c"il2cpp_runtime_invoke", Invoke)(method, object, args.as_ptr(), &mut error);
    error.is_null().then_some(result)
}
unsafe fn call(class: Handle, object: Handle, name: &CStr) -> Option<Handle> { call_with(class, object, name, &[]) }
unsafe fn invoke(class: Handle, name: &CStr) -> Option<Handle> { call(class, ptr::null_mut(), name).filter(|r| !r.is_null()) }
/// A static field that holds a reference or a number.
unsafe fn static_field<T: Default>(class: Handle, name: &CStr) -> Option<T> {
    let field = api!(c"il2cpp_class_get_field_from_name", Member)(class, name.as_ptr());
    if field.is_null() { return None; }
    let mut value = T::default();
    api!(c"il2cpp_field_static_get_value", unsafe extern "C" fn(Handle, Handle))(field, ptr::from_mut(&mut value).cast());
    Some(value)
}
/// A Unity object behind a reference. Destroyed or unset ones keep a managed
/// shell whose native pointer, right after the object header, is null.
unsafe fn alive(object: Handle) -> Option<Handle> {
    (!object.is_null() && !(*object.cast::<Handle>().add(2)).is_null()).then_some(object)
}
unsafe fn position(component: Handle) -> Option<[f32; 2]> {
    let class = api!(c"il2cpp_object_get_class", Get);
    let transform = alive(call(class(component), component, c"get_transform")?)?;
    let boxed = call(class(transform), transform, c"get_position")?;
    if boxed.is_null() { return None; }
    Some(*api!(c"il2cpp_object_unbox", Get)(boxed).cast::<[f32; 2]>())
}
/// Ask an object a yes or no question.
unsafe fn is(object: Handle, name: &CStr) -> Option<bool> {
    let class = api!(c"il2cpp_object_get_class", Get)(object);
    let boxed = call(class, object, name).filter(|r| !r.is_null())?;
    Some(*api!(c"il2cpp_object_unbox", Get)(boxed).cast::<u8>() != 0)
}
/// Whether Unity runs a component; a disabled button ignores clicks.
unsafe fn enabled(component: Handle) -> Option<bool> { is(component, c"get_isActiveAndEnabled") }
/// In a vent, a direction key takes the arrow that points that way. The game
/// itself only accepts clicks on the arrows. Call between frames.
pub(super) unsafe fn steer(key: i32) -> Option<()> {
    // Android key codes of W A S D and the arrow keys.
    let direction = match key { 51 | 19 => [0.0, 1.0], 29 | 21 => [-1.0, 0.0], 47 | 20 => [0.0, -1.0], 32 | 22 => [1.0, 0.0], _ => return None };
    let class = class(c"", c"Vent")?;
    let vent = alive(static_field::<usize>(class, c"currentVent")? as Handle)?;
    let from = position(vent)?;
    let buttons = *field(vent, c"Buttons")?.cast::<Handle>();
    if buttons.is_null() { return None; }
    // Buttons are in this order. An il2cpp array is its length, then elements.
    let ways = [(c"Right", c"ClickRight"), (c"Left", c"ClickLeft"), (c"Center", c"ClickCenter")];
    let mut best = None;
    for (i, (neighbour, click)) in ways.into_iter().enumerate().take(*buttons.cast::<usize>().add(3)) {
        if field(vent, neighbour).and_then(|f| alive(*f.cast::<Handle>())).is_none() { continue; }
        // The game disables the arrow to a vent that is being cleaned.
        let Some(button) = alive(*buttons.cast::<Handle>().add(4 + i)).filter(|b| enabled(*b) == Some(true)) else { continue; };
        let Some(to) = position(button) else { continue; };
        let [x, y] = [to[0] - from[0], to[1] - from[1]];
        let along = x * direction[0] + y * direction[1];
        // Compare squared cosines, and ignore arrows more than 75 degrees away.
        let closeness = along * along / (x * x + y * y);
        if along > 0.0 && closeness > 0.067 && best.is_none_or(|(b, _)| closeness > b) { best = Some((closeness, click)); }
    }
    call(class, vent, best?.1).map(|_| ())
}
/// The first live Unity object of a class that passes the test.
unsafe fn find(class: Handle, test: impl Fn(Handle) -> Option<bool>) -> Option<Handle> {
    let kind = api!(c"il2cpp_type_get_object", Get)(api!(c"il2cpp_class_get_type", Get)(class));
    let resources = class_in(c"UnityEngine.CoreModule.dll", c"UnityEngine", c"Resources")?;
    let all = call_with(resources, ptr::null_mut(), c"FindObjectsOfTypeAll", &[kind])?;
    if all.is_null() { return None; }
    (0..*all.cast::<usize>().add(3)).find_map(|i| alive(*all.cast::<Handle>().add(4 + i)).filter(|o| test(*o) == Some(true)))
}
/// Do what Enter does in a text box on a PC; on a phone the game only listens
/// to the box's own button. Returns true if the box should stay open for more,
/// as the chat does. Call between frames, once the box has the final text.
pub(super) unsafe fn submit() -> Option<bool> {
    let kind = class(c"", c"TextBoxTMP")?;
    let text_box = find(kind, |b| {
        if *field(b, c"hasFocus")? == 0 { return None; }
        enabled(b)
    })?;
    let event = *field(text_box, c"OnEnter")?.cast::<Handle>();
    if event.is_null() { return None; }
    let chat = find(class(c"", c"FreeChatInputField")?, |f| Some(*field(f, c"textArea")?.cast::<Handle>() == text_box)).is_some();
    call(api!(c"il2cpp_object_get_class", Get)(event), event, c"Invoke")?;
    Some(chat)
}
/// Frames left in which opening chat may still take the text cursor.
static mut OPENING: u32 = 0;
/// Open the chat, if its button could be clicked now. Call between frames.
pub(super) unsafe fn open_chat() -> Option<()> {
    let kind = class(c"", c"ChatController")?;
    let chat = find(kind, |c| enabled(c))?;
    enabled(alive(*field(chat, c"chatButton")?.cast::<Handle>())?).filter(|on| *on)?;
    is(chat, c"get_IsClosedOrClosing").filter(|closed| *closed)?;
    // Tasks, the lobby's laptop and the settings menu cover the button.
    if alive(static_field::<usize>(class(c"", c"Minigame")?, c"Instance")? as Handle).is_some() { return None; }
    if find(class(c"", c"OptionsMenuBehaviour")?, |m| enabled(m)).is_some() { return None; }
    call(kind, chat, c"Toggle")?;
    OPENING = 60;
    Some(())
}
/// Close the chat if it is open. Call between frames.
pub(super) unsafe fn close_chat() -> Option<()> {
    let kind = class(c"", c"ChatController")?;
    let chat = find(kind, |c| enabled(c))?;
    is(chat, c"get_IsOpenOrOpening").filter(|open| *open)?;
    call(kind, chat, c"Toggle")?;
    // The game refuses while another window covers the chat.
    if is(chat, c"get_IsOpenOrOpening")? { return None; }
    OPENING = 0;
    Some(())
}
/// Once the chat is open, put the cursor in its text box, as on a PC.
unsafe fn focus_chat() -> Option<()> {
    OPENING -= 1;
    let chat = find(class(c"", c"ChatController")?, |c| enabled(c))?;
    if is(chat, c"get_IsAnimating")? { return None; }
    OPENING = 0;
    if !is(chat, c"get_IsOpenOrOpening")? { return None; }
    // With quick chat only, there is no text box to use.
    let input = alive(*field(chat, c"freeChatField")?.cast::<Handle>())?;
    if !enabled(input)? || !is(input, c"get_Visible")? { return None; }
    call(api!(c"il2cpp_object_get_class", Get)(input), input, c"Focus").map(|_| ())
}
unsafe fn select() -> Option<()> {
    let class = class(c"AmongUs.Data", c"DataManager")?;
    let loaded = api!(c"il2cpp_object_unbox", Get)(invoke(class, c"get_IsSettingsLoaded")?);
    if *loaded.cast::<u8>() == 0 { return None; }
    let input = *field(invoke(class, c"get_Settings")?, c"input")?.cast::<Handle>();
    let mode = field(input, c"inputMode")?.cast::<i32>();
    if (0..KEYBOARD).contains(&*mode) { *mode = KEYBOARD; }
    diag_text(b"desktop controls selected\0".as_ptr().cast());
    Some(())
}
/// What the game takes for the last used input: 0 gamepad, 1 keyboard, 2 touch.
pub(super) unsafe fn input_type() -> Option<i32> {
    static_field(class(c"", c"ActiveInputManager")?, c"currentControlType")
}
/// With a `practice` file in the live directory, go straight to a practice
/// match on The Skeld, without signing in. Returns None until it has started.
unsafe fn practice() -> Option<()> {
    // The game signs in once per run, from its first main menu. Tell it that
    // this has happened, as on every later visit to the menu.
    let kind = class(c"", c"EOSManager")?;
    let account = find(kind, |a| enabled(a))?;
    *field(account, c"hasRunLoginFlow")? = 1;
    if *field(account, c"loginFlowFinished")? == 0 {
        // Once the menu has loaded, do what its Play Offline button does.
        if *field(account, c"FinishedAssets")? != 0 { call(kind, account, c"ContinueInOfflineMode")?; }
        return None;
    }
    let kind = class(c"", c"MainMenuManager")?;
    let menu = find(kind, |m| enabled(m))?;
    // The menu settles for a second first.
    static mut WAIT: u32 = 30;
    if WAIT > 0 { WAIT -= 1; return None; }
    call(kind, menu, c"OpenGameModeMenu")?;
    let kind = class(c"", c"FreeplayPopover")?;
    let maps = find(kind, |m| enabled(m))?;
    call(kind, maps, c"Show")?;
    let mut skeld = 0i32;
    call_with(kind, maps, c"PlayMap", &[ptr::from_mut(&mut skeld).cast()])?;
    diag_text(b"practice: started\0".as_ptr().cast());
    Some(())
}
/// Call from Unity's main thread, between frames.
pub(super) unsafe fn apply(call: usize) {
    extern "C" { fn access(path: *const c_char, mode: i32) -> i32; }
    static mut PRACTICE: i32 = -1; // Not looked for yet, then no or yes.
    if PRACTICE < 0 { PRACTICE = (access(c"/ddb-live/practice".as_ptr(), 0) == 0) as i32; }
    if PRACTICE == 1 && !export(c"il2cpp_init").is_null() && practice().is_some() { PRACTICE = 0; }
    if OPENING > 0 { let _ = focus_chat(); }
    static mut DONE: bool = false;
    if DONE || call % 30 != 0 || export(c"il2cpp_init").is_null() { return; }
    DONE = select().is_some();
}
