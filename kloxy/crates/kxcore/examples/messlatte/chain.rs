//! Score the specified series circuit on actual pin nets, independent of drawing coordinates.
use kxmodel::{Class, PotentialKind, Sheet};

#[derive(Debug)]
struct Part {
    tag: String,
    class: Class,
    ends: [usize; 2],
}

pub(super) fn inspect(sheet: &Sheet) -> Result<(), String> {
    let mut parts = Vec::new();
    for device in &sheet.devices {
        if !matches!(device.class, Class::Switch | Class::Coil) {
            continue;
        }
        let tag = device.tag().trim_start_matches('-').to_owned();
        let [a, b] = device.pins.as_slice() else { return Err(format!("{tag}: expected two pins")) };
        let net = |pin| sheet.net_of(pin).ok_or_else(|| format!("{tag}: disconnected pin {pin:?}"));
        let ends = [net(a.id)?, net(b.id)?];
        parts.push(Part { tag, class: device.class, ends });
    }
    let breaks = sheet.break_potentials();
    let mut supply = Vec::new();
    let mut returns = Vec::new();
    for (i, net) in sheet.nets.iter().enumerate() {
        let Some(p) = net.potential.as_ref().or(breaks[i].as_ref()) else { continue };
        match p.kind.value {
            PotentialKind::DcPlus if p.volts.as_ref().is_some_and(|v| v.value == 24.0) => supply.push(i),
            PotentialKind::DcZero => returns.push(i),
            _ => {}
        }
    }
    let ([start], [end]) = (supply.as_slice(), returns.as_slice()) else { return Err(format!("+24 V: {supply:?}, 0 V: {returns:?}")) };
    verify(&parts, *start, *end)
}

fn verify(parts: &[Part], start: usize, end: usize) -> Result<(), String> {
    let mut path = vec![start];
    for (tag, class) in [("S1", Class::Switch), ("S2", Class::Switch), ("S3", Class::Switch), ("K1", Class::Coil)] {
        let mut candidates = parts.iter().filter(|p| p.tag == tag && p.class == class);
        let (Some(part), None) = (candidates.next(), candidates.next()) else { return Err(format!("Expected one {tag} ({class:?}), found {parts:?}")) };
        let [a, b] = part.ends;
        let next = if path.last() == Some(&a) {
            b
        } else if path.last() == Some(&b) {
            a
        } else {
            return Err(format!("{tag}: {a}/{b} disconnected from {path:?}"));
        };
        if path.contains(&next) {
            return Err(format!("{tag}: bypass at {next}"));
        }
        path.push(next);
    }
    if path.last() != Some(&end) || parts.len() != 4 {
        return Err(format!("Expected return {end} and no additional contacts or coils: {path:?}, {parts:?}"));
    }
    Ok(())
}

#[test]
fn identical_counts_do_not_prove_the_series_path() {
    let mut parts =
        ["S1", "S2", "S3", "K1"].into_iter().enumerate().map(|(i, tag)| Part { tag: tag.into(), class: if i == 3 { Class::Coil } else { Class::Switch }, ends: [i + 1, i] }).collect::<Vec<_>>();
    verify(&parts, 0, 4).unwrap();
    parts[1].ends = [1, 1];
    assert!(verify(&parts, 0, 4).unwrap_err().contains("bypass"));
    parts[1].ends = [2, 1];
    parts[3].ends = [4, 5];
    assert!(verify(&parts, 0, 4).unwrap_err().contains("K1"));
    parts[3].ends = [4, 3];
    parts[2].tag = "S4".into();
    assert!(verify(&parts, 0, 4).unwrap_err().contains("S3"));
}
