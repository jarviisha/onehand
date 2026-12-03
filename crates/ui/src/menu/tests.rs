/// A removal in a menu is said in the danger ink.
#[gpui::test]
fn a_menu_removal_is_drawn_in_the_danger_ink(cx: &mut gpui::TestAppContext) {
    use gpui::Styled as _;
    cx.update(gpui_component::init);
    cx.update(|cx| {
        let mut words = super::removal_words("Delete…".into(), cx);
        assert_eq!(words.style().text.color, Some(crate::status_ink(cx).danger));
    });
}
