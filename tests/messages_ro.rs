//! The finished messages (corner and notification list) in Romanian. Its own binary: the language is global.
use bimrust::i18n::{set_romanian, tr_msg};

#[test]
fn finished_messages_are_translated() {
    set_romanian(false);
    assert_eq!(tr_msg("Comment saved"), "Comment saved");
    set_romanian(true);
    assert_eq!(tr_msg("Comment saved"), "Comentariu salvat");
    assert_eq!(
        tr_msg(r"Project saved: C:\p\a.bimd"),
        r"Proiect salvat: C:\p\a.bimd"
    );
    assert_eq!(
        tr_msg("Recording saved: 4.0 s, 12 keyframes."),
        "Înregistrare salvată: 4.0 s, 12 cadre cheie."
    );
    assert_eq!(
        tr_msg("3 issue(s) resolved: the elements changed in the new version of MEP"),
        "3 probleme rezolvate: elementele s-au schimbat în versiunea nouă a MEP"
    );
    assert_eq!(
        tr_msg("pump.step: STEP, IGES, BREP and FreeCAD files can be opened only on Windows."),
        "pump.step: fișierele STEP, IGES, BREP și FreeCAD se pot deschide doar pe Windows."
    );
    assert_eq!(
        tr_msg("something we do not know: 3"),
        "something we do not know: 3"
    );
}
