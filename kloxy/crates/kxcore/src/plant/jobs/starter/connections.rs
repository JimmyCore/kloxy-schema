use super::*;
use kxplant::plc::{draw, native};
use kxsdk::api::library::plc;

fn run_input(k: &mut Drawing, control: i64, field: i64, x: f64, point: &str) -> Result<ElementId, String> {
    let module = kxplc::Catalog::bundled().get("PCD3.E110").ok_or("Eingangsmodul fehlt.")?;
    let card = plc::native_card("KCHD01", module);
    let page = draw::card_page(k, control, &card, module, (1, 1), None, &|n| Some(plc::row_symbol(n)))?;
    let model = native::read_model(&k.devices());
    let card = model.cards.iter().find(|c| c.sym == page.card).ok_or("Karte fehlt.")?;
    let row = card.channels.iter().find(|c| kxmodel::plcnative::parse_address(&c.address) == Some((1, 1, "DI".into(), 0))).ok_or("Eingang E0 fehlt.")?;
    if row.terminals.len() != 1 {
        return Err("Klemmenbelegung prüfen.".into());
    }
    for (key, value) in [(1, point), (2, "H01"), (3, "Pumpe Betrieb")] {
        draw::set_channel_text(k, row.row, Field::Text(key), value)?;
    }
    let def = plc::native_box(plc::BOX_ONE, "Eingang", 1);
    let (input, view) = put(k, field, &def, [x, 590.], None)?;
    draw::relink(k, view, Some(row.row), None)?;
    Ok(input)
}

pub(super) fn position(k: &mut Drawing, page: i64, device: ElementId, index: usize) -> Result<P, String> {
    let sheet = k.open_sheet(page).ok_or("Blatt fehlt.")?;
    let model = Store::sheet(k, sheet).ok_or("Blatt fehlt.")?;
    model.devices.iter().find(|d| d.id == device).and_then(|d| d.pins.get(index)).map(|p| p.at).ok_or_else(|| "Anschluss fehlt.".into())
}

#[derive(serde::Serialize)]
pub(super) struct DeviceRef {
    key: &'static str,
    placement: PlacementId,
    field: ElementId,
    pins: std::collections::BTreeMap<String, ElementId>,
}

pub(super) fn electrical(k: &mut Drawing, page: i64, control: i64, points: &[String], labels: &[String; 4]) -> Result<Vec<DeviceRef>, String> {
    let mut masters = vec![];
    let mut sources = vec![];
    for ((item, label_text), (id, x, names)) in
        MIXED.iter().zip(labels).zip([("KCHM01", 220., &["S", "R"][..]), ("KCHY01", 550., &["Y", "U"][..]), ("KCHT01", 810., &["X"][..]), ("KCHT01", 1010., &["X"][..])])
    {
        let def = symbols::field(id, "Ger_M", names, false);
        let tag = format!("{}{}", item.code, item.number);
        let (device, placement) = put(k, page, &def, [x, 200.], Some(&tag))?;
        ops::apply(k, page, |sheet| Edit::SetDeviceText { sheet, device, field: Field::Text(3), text: format!("H01.{tag}") }).map_err(|e| e.to_string())?;

        label(k, page, [x - 70., 145.], label_text, 11.)?;
        let sheet = k.open_sheet(page).ok_or("Blatt fehlt.")?;
        let model = Store::sheet(k, sheet).ok_or("Blatt fehlt.")?;
        let symbol = model.devices.iter().find(|d| d.id == device).ok_or("Gerät fehlt.")?;
        let mut pins = std::collections::BTreeMap::new();
        for name in names {
            let mut candidates = symbol.pins.iter().filter(|p| p.name == *name);
            let pin = candidates.next().ok_or("Benannter Anschluss fehlt.")?;
            if candidates.next().is_some() {
                return Err("Mehrdeutiger Anschluss.".into());
            }
            sources.push(pin.at);
            pins.insert(pin.name.clone(), pin.id);
        }
        masters.push(DeviceRef { key: item.id, placement, field: device, pins });
    }
    if sources.len() != points.len() {
        return Err("Anschlüsse und Datenpunkte stimmen nicht überein.".into());
    }
    for (i, (from, point)) in sources.iter().zip(points).enumerate() {
        let x = from[0];
        let (terminal, _) = put(k, page, &symbols::terminal(), [x, 390.], Some(&format!("X{}", i + 1)))?;
        let sheet = k.open_sheet(page).ok_or("Blatt fehlt.")?;
        let model = Store::sheet(k, sheet).ok_or("Blatt fehlt.")?;
        let strip = model.devices.iter().find(|d| d.id == terminal).ok_or("Klemme fehlt.")?;
        for (pin, name) in strip.pins.iter().zip(["1a", "1b"]) {
            k.apply(&Edit::SetPinName { sheet, pin: pin.id, name: name.into() }).map_err(|e| e.to_string())?;
        }
        let channel = ["DO offen", "AS1 · E0", "AO offen", "AI offen", "AI offen", "AI offen"][i];
        let input = if i == 1 {
            run_input(k, control, page, x, point)?
        } else {
            let def = symbols::field(&format!("KCHA{i:02}"), "Ger_A", &[&format!("P{}", i + 1)], true);
            let (input, _) = put(k, page, &def, [x, 630.], Some(&format!("A{}", i + 1)))?;
            ops::apply(k, page, |sheet| Edit::SetDeviceText { sheet, device: input, field: Field::Text(3), text: point.clone() }).map_err(|e| e.to_string())?;
            input
        };
        let mut pins = [position(k, page, terminal, 0)?, position(k, page, terminal, 1)?];
        pins.sort_by(|a, b| a[1].total_cmp(&b[1]));
        let to = position(k, page, input, 0)?;
        path(k, page, &[*from, pins[0]])?;
        path(k, page, &[pins[1], to])?;
        label(k, page, [x - 38., 715.], channel, 13.)?;
    }
    Ok(masters)
}

pub(super) fn hydraulic(k: &mut Drawing, page: i64, masters: &[DeviceRef], labels: &[String; 4]) -> Result<(), String> {
    for (((item, label_text), at), master) in MIXED.iter().zip(labels).zip([[530., 510.], [300., 510.], [790., 510.], [790., 270.]]).zip(masters) {
        let (view, _) = put(k, page, &symbols::process(item.code), at, None)?;
        ops::apply(k, page, |sheet| Edit::LinkPrinciple { sheet, view, master: master.placement }).map_err(|e| e.to_string())?;
        label(k, page, [at[0] - 65., at[1] + 75.], label_text, 12.)?;
    }
    for endpoints in [
        [[100., 510.], [270., 510.]],
        [[330., 510.], [500., 510.]],
        [[560., 510.], [760., 510.]],
        [[820., 510.], [1060., 510.]],
        [[1060., 270.], [820., 270.]],
        [[760., 270.], [300., 270.]],
        [[300., 270.], [100., 270.]],
        [[300., 270.], [300., 480.]],
    ] {
        path(k, page, &endpoints)?;
    }
    label(k, page, [945., 535.], "Vorlauf", 14.)?;
    label(k, page, [945., 295.], "Rücklauf", 14.)?;
    label(k, page, [335., 390.], "Beimischung", 12.)?;
    Ok(())
}
