//! Original symbols embedded in the training drawing.
use kxmodel::{
    symbol::{Form, Graphic, Lettering, SymbolDefinition, SymbolPin, SymbolPort, TextField},
    Family, Field, Role, P,
};

fn graphic(form: Form) -> Graphic {
    Graphic { form, look: Default::default(), radius: None }
}
fn line(from: P, to: P) -> Graphic {
    graphic(Form::Line { from, to })
}
fn text(field: Field, area: [f64; 4]) -> TextField {
    TextField { field, lettering: Lettering { area, look: Default::default() }, sample: String::new() }
}

pub fn field(id: &str, family: &str, names: &[&str], down: bool) -> SymbolDefinition {
    let width = if names.len() == 2 { 180. } else { 100. };
    let bottom = if down { -60. } else { 0. };
    let caption = bottom + if down { 12. } else { 21. };
    let mut def = SymbolDefinition {
        id: id.into(),
        name: id.into(),
        role: Role::Main,
        family: Family::new(family),
        device: true,
        frame: [-width / 2., bottom, width, 60.],
        drawing: vec![graphic(Form::Rect { area: [-width / 2., bottom, width, 60.] })],
        fields: vec![text(Field::Tag, [-width / 2. + 8., caption + 14., width - 16., 13.]), text(Field::Text(3), [-width / 2. + 8., caption, width - 16., 11.])],
        ..Default::default()
    };
    for (i, name) in names.iter().enumerate() {
        let x = (i as f64 - (names.len() - 1) as f64 / 2.) * 120.;
        def.pins.push(SymbolPin { name: name.to_string(), at: [x, 0.], lettering: Lettering { area: [x + 5., if down { -17. } else { 5. }, 35., 11.], look: Default::default() } });
    }
    def
}

pub fn terminal() -> SymbolDefinition {
    let mut def = field("KCHX01", "Kle_X", &["1", "2"], false);
    def.frame = [-10., -10., 20., 20.];
    def.drawing = vec![graphic(Form::Rect { area: def.frame }), line([0., -10.], [0., 10.])];
    def.fields = vec![text(Field::Tag, [17., -6., 60., 14.])];
    for (pin, y) in def.pins.iter_mut().zip([-10., 10.]) {
        pin.at = [0., y];
        pin.lettering.area = [-27., y - 5., 22., 11.];
    }
    def
}

pub fn process(code: &str) -> SymbolDefinition {
    let mut drawing = vec![];
    let mut ports = vec![[-30., 0.], [30., 0.]];
    match code {
        "MV" | "RV" => {
            drawing.extend([line([-30., -20.], [30., 20.]), line([-30., 20.], [30., -20.]), line([-30., -20.], [-30., 20.]), line([30., -20.], [30., 20.])]);
            if code == "MV" {
                drawing.push(line([0., 0.], [0., -30.]));
                ports.push([0., -30.]);
            }
        }
        "VE" | "WR" | "KL" => {
            drawing.push(graphic(Form::Rect { area: [-30., -25., 60., 50.] }));
            drawing.push(line([-30., -25.], [30., 25.]));
            if code == "WR" {
                drawing.push(line([-30., 25.], [30., -25.]));
            }
            if code == "VE" {
                drawing.push(graphic(Form::Oval { area: [-20., -20., 40., 40.] }));
            }
        }
        "CO" => {
            ports.clear();
            drawing.push(graphic(Form::Rect { area: [-30., -25., 60., 50.] }));
            drawing.push(graphic(Form::Oval { area: [-14., -14., 28., 28.] }));
        }
        "PU" => {
            drawing.extend([graphic(Form::Oval { area: [-30., -30., 60., 60.] }), line([-15., -25.], [30., 0.]), line([-15., 25.], [30., 0.])]);
        }
        _ => {
            drawing.extend([line([-30., 0.], [30., 0.]), line([0., 0.], [0., 16.]), graphic(Form::Oval { area: [-14., 16., 28., 28.] })]);
        }
    }
    SymbolDefinition {
        id: format!("KCH{code}P"),
        name: format!("Prinzip {code}"),
        device: true,
        role: Role::Other,
        frame: [-30., -30., 60., 75.],
        drawing,
        ports: ports.into_iter().map(|at| SymbolPort { at, look: None }).collect(),
        fields: vec![text(Field::Tag, [-40., -50., 80., 12.])],
        ..Default::default()
    }
}
