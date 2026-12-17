//! Locks kept by what an element is and where it lies, in their file beside the schematic.

use super::super::open_sample;
use kxsdk::api::editing::locks::{locks_path, Locks};

const PAGE: i64 = 102;

#[test]
fn devices_and_wires_stay_locked_while_other_objects_come_and_go() {
    let (_b, mut s) = open_sample("locks");
    let m = s.model(PAGE).unwrap();
    let dev = m.devices.iter().rev().find(|d| d.members.len() > 1).expect("a device of several elements").clone();
    let wire = m.wires.iter().find(|w| m.device_of(w.id).is_none()).unwrap().id;
    // one part of a device locks the whole device
    assert!(s.set_user_lock(PAGE, &[dev.members[1], wire], true) > 0);
    let on = s.model(PAGE).unwrap().user_locked.clone();
    assert!(dev.members.iter().all(|i| on.contains(i)) && on.contains(&wire));
    assert_eq!(on.len(), dev.members.len() + 1);
    // the file names them by what they are and where they lie
    let keys = Locks { pages: s.lock_keys() };
    assert_eq!(keys.pages[&PAGE].len(), 2, "one key for the device, one for the wire");
    // an object before them goes away: the places shift, the locks stay
    let first_free = m.wires.iter().map(|w| w.id).find(|i| !on.contains(i) && m.pos_of(*i) < m.pos_of(dev.id)).expect("a free wire drawn before the device");
    s.delete_objects(PAGE, &[first_free]);
    assert_eq!(s.model(PAGE).unwrap().user_locked.len(), on.len());
    // saved, read again and applied once the locks are off
    let dir = kxtest::Temp::new("domain-locks");
    let p = locks_path(&dir.join("X.ewf"));
    let l = Locks { pages: s.lock_keys() };
    l.save(&p).unwrap();
    assert_eq!(Locks::load(&p), l);
    s.set_user_lock(PAGE, &[wire, dev.id], false);
    assert!(s.lock_keys().is_empty());
    s.apply_lock_keys(&Locks::load(&p).pages);
    assert_eq!(s.model(PAGE).unwrap().user_locked.len(), on.len());
    // unlocked: the file goes away
    s.set_user_lock(PAGE, &[wire, dev.id], false);
    Locks { pages: s.lock_keys() }.save(&p).unwrap();
    assert!(!p.exists());
}
