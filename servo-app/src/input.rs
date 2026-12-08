//! Conversion from winit input events to Servo [`InputEvent`]s.

use servo::{
    Code, DevicePoint, InputEvent, Key, KeyState, KeyboardEvent, Location, Modifiers, MouseButton,
    MouseButtonAction, MouseButtonEvent, MouseMoveEvent, NamedKey, WebViewPoint, WheelDelta,
    WheelEvent, WheelMode,
};
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, KeyEvent, MouseButton as WinitMouseButton, MouseScrollDelta};
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey as WinitNamedKey};

/// Wraps a physical-pixel cursor position as a device-space webview point.
fn point(position: PhysicalPosition<f64>) -> WebViewPoint {
    #[allow(clippy::cast_possible_truncation)]
    WebViewPoint::Device(DevicePoint::new(position.x as f32, position.y as f32))
}

/// Maps winit modifier state onto keyboard-types modifiers.
pub fn modifiers(state: ModifiersState) -> Modifiers {
    let mut modifiers = Modifiers::empty();
    modifiers.set(Modifiers::SHIFT, state.shift_key());
    modifiers.set(Modifiers::CONTROL, state.control_key());
    modifiers.set(Modifiers::ALT, state.alt_key());
    modifiers.set(Modifiers::META, state.super_key());
    modifiers
}

/// A cursor-move event.
pub fn mouse_move(position: PhysicalPosition<f64>) -> InputEvent {
    InputEvent::MouseMove(MouseMoveEvent::new(point(position)))
}

/// A mouse button event, if the button is one Servo models.
pub fn mouse_button(
    state: ElementState,
    button: WinitMouseButton,
    position: PhysicalPosition<f64>,
) -> Option<InputEvent> {
    let button = match button {
        WinitMouseButton::Left => MouseButton::Primary,
        WinitMouseButton::Right => MouseButton::Secondary,
        WinitMouseButton::Middle => MouseButton::Auxiliary,
        WinitMouseButton::Back => MouseButton::Back,
        WinitMouseButton::Forward => MouseButton::Forward,
        WinitMouseButton::Other(_) => return None,
    };
    let action = match state {
        ElementState::Pressed => MouseButtonAction::Down,
        ElementState::Released => MouseButtonAction::Up,
    };
    Some(InputEvent::MouseButton(MouseButtonEvent::new(
        action,
        button,
        point(position),
    )))
}

/// A wheel/scroll event.
pub fn wheel(delta: MouseScrollDelta, position: PhysicalPosition<f64>) -> InputEvent {
    let (x, y, mode) = match delta {
        MouseScrollDelta::LineDelta(dx, dy) => (
            f64::from(dx) * 76.0,
            f64::from(dy) * 76.0,
            WheelMode::DeltaLine,
        ),
        MouseScrollDelta::PixelDelta(delta) => (delta.x, delta.y, WheelMode::DeltaPixel),
    };
    InputEvent::Wheel(WheelEvent::new(
        WheelDelta { x, y, z: 0.0, mode },
        point(position),
    ))
}

/// A keyboard event, if the key can be represented for Servo.
pub fn keyboard(event: &KeyEvent, modifiers_state: ModifiersState) -> Option<InputEvent> {
    let key = match &event.logical_key {
        WinitKey::Character(text) => Key::Character(text.to_string()),
        WinitKey::Named(named) => Key::Named(map_named(*named)?),
        _ => return None,
    };
    let state = match event.state {
        ElementState::Pressed => KeyState::Down,
        ElementState::Released => KeyState::Up,
    };
    let event = KeyboardEvent::new_without_event(
        state,
        key,
        Code::Unidentified,
        Location::Standard,
        modifiers(modifiers_state),
        event.repeat,
        false,
    );
    Some(InputEvent::Keyboard(event))
}

/// Maps the named keys Servo needs for basic navigation and editing.
fn map_named(named: WinitNamedKey) -> Option<NamedKey> {
    use NamedKey as Servo;
    use WinitNamedKey as Winit;
    Some(match named {
        Winit::Enter => Servo::Enter,
        Winit::Backspace => Servo::Backspace,
        Winit::Tab => Servo::Tab,
        Winit::Escape => Servo::Escape,
        Winit::Delete => Servo::Delete,
        Winit::Home => Servo::Home,
        Winit::End => Servo::End,
        Winit::ArrowLeft => Servo::ArrowLeft,
        Winit::ArrowRight => Servo::ArrowRight,
        Winit::ArrowUp => Servo::ArrowUp,
        Winit::ArrowDown => Servo::ArrowDown,
        Winit::PageUp => Servo::PageUp,
        Winit::PageDown => Servo::PageDown,
        _ => return None,
    })
}
