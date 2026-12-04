//! Xor回归使用原runner本身：重入缓冲内Down/Wheel/Up/Focus不可被第二队列改序。
use super::*;
use crate::dpi::PhysicalPosition;
use crate::event::{
    DeviceId, ElementState, MouseButton, MouseScrollDelta, MouseWheelPointer, TouchPhase,
};
use crate::keyboard::ModifiersState;

fn event(event: WindowEvent) -> Event<()> {
    Event::WindowEvent {
        window_id: WindowId::from(7),
        event,
    }
}
fn wheel(x: f64) -> Event<()> {
    event(WindowEvent::MouseWheel {
        device_id: DeviceId::dummy(),
        delta: MouseScrollDelta::LineDelta(0., 1.),
        phase: TouchPhase::Moved,
        pointer: Some(MouseWheelPointer {
            position: PhysicalPosition::new(x, -20.),
            scale_factor: 1.5,
            modifiers: ModifiersState::CONTROL | ModifiersState::SHIFT,
        }),
    })
}

#[test]
fn reentrant_original_runner_keeps_down_wheel_up_focus_and_nested_wheel_order() {
    let runner = Rc::new(EventLoopRunner::<()>::new(0));
    let seen = Rc::new(RefCell::new(Vec::new()));
    let weak = Rc::downgrade(&runner);
    let output = Rc::clone(&seen);
    // 安全：闭包只捕获拥有的Rc/Weak，测试末尾按原合同clear，不借栈对象。
    unsafe {
        runner.set_event_handler(move |input| {
            let runner = weak.upgrade().unwrap();
            match input {
                Event::UserEvent(()) => {
                    runner.send_event(event(WindowEvent::MouseInput {
                        device_id: DeviceId::dummy(),
                        state: ElementState::Pressed,
                        button: MouseButton::Right,
                    }));
                    runner.send_event(wheel(150.));
                    runner.send_event(event(WindowEvent::MouseInput {
                        device_id: DeviceId::dummy(),
                        state: ElementState::Released,
                        button: MouseButton::Right,
                    }));
                    runner.send_event(event(WindowEvent::Focused(false)));
                }
                Event::WindowEvent {
                    event: WindowEvent::MouseInput { state, .. },
                    ..
                } => {
                    output.borrow_mut().push(if state == ElementState::Pressed {
                        "down"
                    } else {
                        "up"
                    });
                    if state == ElementState::Pressed {
                        runner.send_event(wheel(300.));
                    }
                }
                Event::WindowEvent {
                    event:
                        WindowEvent::MouseWheel {
                            pointer: Some(pointer),
                            ..
                        },
                    ..
                } => {
                    assert_eq!(pointer.scale_factor, 1.5);
                    assert!(pointer.modifiers.control_key() && pointer.modifiers.shift_key());
                    output.borrow_mut().push(if pointer.position.x == 150. {
                        "wheel-original"
                    } else {
                        "wheel-nested"
                    });
                }
                Event::WindowEvent {
                    event: WindowEvent::Focused(false),
                    ..
                } => output.borrow_mut().push("focus-lost"),
                other => panic!("非预期原事件：{other:?}"),
            }
        });
    }
    runner.send_event(Event::UserEvent(()));
    runner.clear_event_handler();
    assert!(runner.take_panic_error().is_ok(), "原runner回调不得panic");
    assert_eq!(
        *seen.borrow(),
        ["down", "wheel-original", "up", "focus-lost", "wheel-nested"]
    );
}
