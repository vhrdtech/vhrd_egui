//! The wheel's keys, bound by hand and from a preset.

use ve_chart::{
    StripAction, StripKeys, StripWheel, WheelGesture, WheelKey, WheelKeys, WheelPreset, strip_wheel,
};

#[test]
fn a_key_that_another_gesture_holds_is_refused_or_swapped() {
    let resolve = WheelPreset::Resolve.keys();
    let refused = resolve
        .with(WheelGesture::Zoom, WheelKey::Command)
        .unwrap_err();
    assert_eq!(refused.holder, WheelGesture::Along);
    assert_eq!(refused.to_string(), "Ctrl+Wheel is held by Scroll time");
    let (swapped, holder) = resolve.swapped(WheelGesture::Zoom, WheelKey::Shift);
    assert_eq!(holder, Some(WheelGesture::Fast));
    assert_eq!(
        (swapped.zoom(), swapped.along(), swapped.fast()),
        (WheelKey::Shift, WheelKey::Command, WheelKey::Alt)
    );
    assert_eq!(swapped.preset(), None);
    assert!(WheelKeys::new(WheelKey::Alt, WheelKey::Alt, WheelKey::Shift).is_err());
}

#[test]
fn over_a_strip_the_plain_wheel_is_a_key_like_the_others() {
    let keys = WheelPreset::Resolve.strip_keys();
    let refused = keys.with(WheelGesture::Along, None).unwrap_err();
    assert_eq!(refused.to_string(), "Wheel is held by Zoom time");
    assert!(StripKeys::new(None, None, Some(WheelKey::Alt)).is_err());
}

#[test]
fn what_an_app_saves_reads_back() {
    for gesture in WheelGesture::ALL {
        assert_eq!(WheelGesture::from_id(gesture.id()), Some(gesture));
        let strip = gesture.strip_id();
        assert_eq!(WheelGesture::from_strip_id(strip), Some(gesture));
        assert_ne!(strip, gesture.id());
    }
    for key in WheelKey::ALL {
        assert_eq!(WheelKey::from_name(key.name()), Some(key));
    }
    for preset in WheelPreset::ALL {
        assert_eq!(WheelPreset::from_id(preset.id()), Some(preset));
        assert_eq!(preset.keys().preset(), Some(preset));
        assert_eq!(preset.strip_keys().preset(), Some(preset));
    }
}

#[test]
fn a_strip_zooms_up_and_down_and_moves_sideways() {
    let turn = |dx, dy, zoom, along, fast| {
        strip_wheel(StripWheel {
            dx,
            dy,
            zoom,
            along,
            fast,
        })
    };
    let act = |time, zoom| StripAction { time, zoom };
    assert_eq!(turn(0.0, 4.0, true, false, false), act(0.0, 4.0));
    assert_eq!(turn(-4.0, 2.0, true, false, true), act(20.0, 10.0));
    assert_eq!(turn(-1.0, -4.0, false, true, false), act(4.0, 0.0));
    assert_eq!(turn(-4.0, -4.0, false, false, false), act(4.0, 0.0));
}
