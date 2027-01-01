//! Replay the same process-wide provider across changing UI modes.
use hexu_update_api::BackgroundUpdates;
use hexu_update_policy_plugin::UpdatePolicy;

#[test]
fn background_work_follows_the_current_session() {
    // Four ticks, each choosing one of four independent lifecycle events.
    // Model active blockers as a set of bits, independent of the plugin.
    let policy: &dyn BackgroundUpdates = &UpdatePolicy;
    for schedule in 0..256u16 {
        let (mut benchmark, mut scripted) = (false, false);
        let mut blockers = 0u8;
        for tick in 0..4 {
            match (schedule >> (2 * tick)) & 3 {
                0 => {
                    // Restart in benchmark mode.
                    benchmark = true;
                    scripted = false;
                    blockers = 1;
                }
                1 => {
                    scripted = !scripted;
                    blockers ^= 2;
                }
                2 => {
                    // An ordinary restart clears both launch modes.
                    benchmark = false;
                    scripted = false;
                    blockers = 0;
                }
                _ => {} // Poll again without changing the session.
            }
            assert_eq!(
                policy.enabled(benchmark, scripted),
                blockers == 0,
                "schedule {schedule:#010b}, tick {tick}"
            );
        }
    }
}
