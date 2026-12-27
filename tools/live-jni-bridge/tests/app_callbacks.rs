use ddb_fixture_jni::general as g;
use g::CallbackRequest;

#[test]
fn callback_request_is_closed_and_bounded() {
    assert!(matches!(CallbackRequest::parse(b"CALLBACK_LOOKUP 0 3 update"),
        Some(CallbackRequest::Lookup { slot: 0, kind: 3, name: b"update" })));
    assert!(matches!(CallbackRequest::parse(b"CALLBACK_INVOKE 7 3 -2147483648"),
        Some(CallbackRequest::Invoke { slot: 7, kind: 3, value: i32::MIN })));
    assert!(matches!(CallbackRequest::parse(b"CALLBACK_INVOKE 0 1 0"),
        Some(CallbackRequest::Invoke { slot: 0, kind: 1, value: 0 })));
    for packet in [
        b"CALLBACK_LOOKUP 8 3 update".as_slice(),
        b"CALLBACK_LOOKUP 0 4 update",
        b"CALLBACK_LOOKUP 0 3 <init>",
        b"CALLBACK_LOOKUP 0 3 java/lang/System",
        b"CALLBACK_LOOKUP 0 3 owner.method",
        b"CALLBACK_LOOKUP 0 3 aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        b"CALLBACK_LOOKUP 0 3 update extra",
        b"CALLBACK_INVOKE 0 1 1",
        b"CALLBACK_INVOKE 0 3 2147483648",
        b"CALLBACK_INVOKE 0 3 -2147483649",
        b"CALLBACK_INVOKE 8 3 0",
        b"CALLBACK_INVOKE 0 4 0",
        b"CALLBACK_INVOKE 0 3 0 extra",
        b"CALLBACK_STATIC 0 3 update",
    ] {
        assert!(CallbackRequest::parse(packet).is_none());
    }
}
#[test]
fn exact_callback_descriptor_argument_and_result_types() {
    assert_eq!(g::CALLBACK_SIGNATURES, [b"()V\0".as_slice(), b"()I\0", b"(I)V\0", b"(I)I\0"]);
    for kind in 0..4 {
        for value in [i64::from(i32::MIN), -1, 0, 1, i64::from(i32::MAX), i64::MAX] {
            let fits = i32::try_from(value).is_ok();
            assert_eq!(g::callback_value_valid(kind, value, false), if kind >= 2 { fits } else { value == 0 });
            assert_eq!(g::callback_value_valid(kind, value, true), if kind % 2 == 1 { fits } else { value == 0 });
        }
    }
    assert!(!g::callback_value_valid(4, 0, false));
    assert!(!g::callback_value_valid(4, 0, true));
}
