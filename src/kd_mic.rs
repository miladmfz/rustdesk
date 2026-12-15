pub(crate) fn is_cable(name: &str) -> bool {
    name.trim()
        .eq_ignore_ascii_case("CABLE Input (VB-Audio Virtual Cable)")
}
pub(crate) fn permit(active: bool, audio: bool, remote: bool, cable: bool) -> bool {
    !active && audio && remote && cable
}
pub(crate) fn confirmed(requested: bool, echoed: bool, accepted: bool) -> bool {
    accepted && requested == echoed
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dedicated_output_only() {
        assert!(is_cable("CABLE Input (VB-Audio Virtual Cable)"));
        for s in [
            "Speakers",
            "CABLE In 16ch (VB-Audio Virtual Cable)",
            "CABLE Output (VB-Audio Virtual Cable)",
            "CABLE Input (Other)",
        ] {
            assert!(!is_cable(s));
        }
    }
    #[test]
    fn mode_requires_ack() {
        assert!(confirmed(true, true, true));
        assert!(confirmed(false, false, true));
        assert!(!confirmed(true, false, true));
        assert!(!confirmed(false, true, true));
        assert!(!confirmed(true, true, false));
    }
    #[test]
    fn requires_audio_remote_and_idle() {
        for i in 0..16 {
            assert_eq!(
                permit(i & 8 != 0, i & 4 != 0, i & 2 != 0, i & 1 != 0),
                i == 7
            );
        }
    }
}
