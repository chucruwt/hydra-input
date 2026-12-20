//! Critérios de aceite: `NullSource`/`NullSink` respeitam os contratos
//! e o `MockClock` é determinístico (testes sem hardware).

use hydra_input::backends::null::{NullSink, NullSource};
use hydra_input::core::device::DeviceId;
use hydra_input::core::event::Timestamp;
use hydra_input::core::state::DeviceState;
use hydra_input::ports::clock::{Clock, MockClock};
use hydra_input::ports::sink::{VirtualDeviceSink, VirtualDeviceSpec};
use hydra_input::ports::source::DeviceSource;

#[test]
fn null_source_respects_contract() {
    let mut source = NullSource::default();

    assert!(source.enumerate().unwrap().is_empty());

    source.open(&[DeviceId::new(1), DeviceId::new(2)]).unwrap();
    assert_eq!(source.open_ids(), &[DeviceId::new(1), DeviceId::new(2)]);

    // Idempotência: abrir de novo não duplica.
    source.open(&[DeviceId::new(2), DeviceId::new(3)]).unwrap();
    assert_eq!(
        source.open_ids(),
        &[DeviceId::new(1), DeviceId::new(2), DeviceId::new(3)]
    );

    assert!(source.poll_events().unwrap().is_empty());

    source.close(DeviceId::new(1)).unwrap();
    assert_eq!(source.open_ids(), &[DeviceId::new(2), DeviceId::new(3)]);
}

#[test]
fn null_sink_yields_distinct_handles() {
    let mut sink = NullSink::default();

    let a = sink.create(VirtualDeviceSpec::gamepad("A")).unwrap();
    let b = sink.create(VirtualDeviceSpec::gamepad("B")).unwrap();
    assert_ne!(a, b);

    sink.apply(a, &DeviceState::neutral(DeviceId::new(0)))
        .unwrap();
    sink.destroy(b).unwrap();
}

#[test]
fn mock_clock_is_deterministic() {
    let clock = MockClock::new(Timestamp::ZERO);
    assert_eq!(clock.now(), Timestamp::ZERO);

    clock.advance(1_000);
    assert_eq!(clock.now(), Timestamp::from_nanos(1_000));

    clock.set(Timestamp::from_nanos(9_999));
    assert_eq!(clock.now(), Timestamp::from_nanos(9_999));
}
