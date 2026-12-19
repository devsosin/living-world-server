use super::*;

#[test]
fn trims_and_enforces_length_and_control_characters() {
    assert_eq!(clean("  용사  "), Some("용사"));
    assert_eq!(clean("a b"), Some("a b"));
    assert_eq!(clean(&"가".repeat(16)), Some("가".repeat(16).as_str()));
    assert_eq!(clean(&"가".repeat(17)), None);
    assert_eq!(clean("   "), None);
    assert_eq!(clean(""), None);
    assert_eq!(clean("a\nb"), None);
}
