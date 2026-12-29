//! Tones. What of a graph is heard now (`heard`), and in a page the browser's own oscillators that play it (`Sound`). Volumes, limits and the way
//! from an oscillator to the loudspeaker are those Desmos uses, written down by listening to what its page asks of the browser (tools/tones.mjs).
use crate::graph::Graph;
use crate::value::{Data, Thing, Ty, Val};

/// [frequency, volume] of the tones of one item
pub type Voices = Vec<[f64; 2]>;

/// an oscillator's strength: full volume is 1/4, and high tones may not be louder than low ones sound
fn strength(frequency: f64, volume: f64) -> f64 {
    let can = (20.0..=20_000.0).contains(&frequency) && volume > 0.0 && volume.is_finite();
    if can { volume.min(10.0).min(660.0 / frequency) / 4.0 } else { 0.0 }
}

/// does a formula speak of tones, so that there is a button for them?
pub fn speaks(latex: &serde_json::Value) -> bool {
    latex.as_str().is_some_and(|t| t.contains("\\operatorname{tone}"))
}

/// The items that are tones, by their places in the list, with frequencies and strengths. Definitions are heard like any other; hidden is silent
pub fn heard(g: &mut Graph) -> Vec<(usize, Voices)> {
    let mut all = vec![];
    for i in 0..g.items.len() {
        let Some(d) = g.items[i].def.filter(|_| g.items[i].curve.is_none() && !g.items[i].hidden) else { continue };
        g.ready(d);
        let def = &g.defs[d as usize];
        if def.error.is_some() || def.params.is_some() || !matches!(def.ty, Ty::Thing(Thing::Tone) | Ty::Things(Thing::Tone)) {
            continue;
        }
        g.fresh(d);
        let one = |t: &Data| { let (f, v) = (t.fact(0).v(), t.fact(1).v()); [f, strength(f, v)] };
        let voices: Voices = match &g.defs[d as usize].val {
            Val::Thing(t) => vec![one(t)],
            Val::Things(l) => l.iter().map(|t| one(t)).collect(),
            _ => vec![],
        };
        all.push((i, voices.into_iter().filter(|v| v[1] > 0.0).collect()));
    }
    all
}

#[cfg(target_arch = "wasm32")]
pub use page::Sound;

#[cfg(target_arch = "wasm32")]
mod page {
    use super::Voices;
    use std::collections::HashMap;
    use wasm_bindgen::JsValue;
    use web_sys::{AudioContext, AudioParam, GainNode, OscillatorNode};

    struct Voice {
        from: OscillatorNode,
        loud: GainNode,
        now: [f64; 2],
    }
    impl Drop for Voice {
        fn drop(&mut self) {
            // it fades before it ends: no crack
            let _ = to(&self.loud.gain(), 0.0, &self.loud.context());
            let _ = self.from.stop_with_when(self.loud.context().current_time() + 0.05);
        }
    }
    /// the way out of the engine's tones; it exists once somebody has pressed the button, before that a browser allows no sound
    pub struct Sound {
        out: AudioContext,
        all: GainNode,
        items: HashMap<String, (GainNode, Vec<Voice>)>,
        on: bool,
    }

    fn to(p: &AudioParam, v: f64, c: &web_sys::BaseAudioContext) -> Result<(), JsValue> {
        p.set_target_at_time(v as f32, c.current_time(), 0.005).map(|_| ())
    }

    impl Sound {
        pub fn new() -> Result<Sound, JsValue> {
            let out = AudioContext::new()?;
            let _ = out.resume()?;
            let all = out.create_gain()?;
            all.gain().set_value(0.0);
            let even = out.create_dynamics_compressor()?;
            for (p, v) in [(even.threshold(), -10.0), (even.knee(), 4.0), (even.ratio(), 20.0), (even.attack(), 0.01), (even.release(), 0.01)] {
                p.set_value(v);
            }
            all.connect_with_audio_node(&even)?;
            even.connect_with_audio_node(&out.destination())?;
            Ok(Sound { out, all, items: HashMap::new(), on: false })
        }

        /// from now on these are heard, by the names of their items, and nothing else
        pub fn play(&mut self, now: Vec<(String, Voices)>) -> Result<(), JsValue> {
            let on = now.iter().any(|(_, v)| !v.is_empty());
            self.items.retain(|id, _| now.iter().any(|(n, v)| n == id && !v.is_empty()));
            for (id, voices) in now.into_iter().filter(|(_, v)| !v.is_empty()) {
                if !self.items.contains_key(&id) {
                    let own = self.out.create_gain()?;
                    own.gain().set_value(0.5);
                    own.connect_with_audio_node(&self.all)?;
                    self.items.insert(id.clone(), (own, vec![]));
                }
                let (own, has) = self.items.get_mut(&id).unwrap();
                has.truncate(voices.len());
                for (k, v) in voices.into_iter().enumerate() {
                    if k == has.len() {
                        let (from, loud) = (self.out.create_oscillator()?, self.out.create_gain()?);
                        loud.gain().set_value(0.0);
                        from.frequency().set_value(v[0] as f32);
                        from.connect_with_audio_node(&loud)?;
                        loud.connect_with_audio_node(own)?;
                        from.start()?;
                        has.push(Voice { from, loud, now: [v[0], 0.0] });
                    }
                    let one = &mut has[k];
                    if one.now[0] != v[0] {
                        one.from.frequency().set_target_at_time(v[0] as f32, self.out.current_time(), 0.0001)?;
                    }
                    if one.now[1] != v[1] {
                        to(&one.loud.gain(), v[1], &self.out)?;
                    }
                    one.now = v;
                }
            }
            if on != self.on {
                self.on = on;
                to(&self.all.gain(), on as u8 as f64, &self.out)?;
            }
            Ok(())
        }
    }
    impl Drop for Sound {
        fn drop(&mut self) {
            let _ = self.out.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// the strengths Desmos gives its oscillators (tools/tones.mjs)
    #[test]
    fn strengths_as_in_desmos() {
        for (f, v, theirs) in [(440.0, 0.5, 0.125), (550.0, 0.2, 0.05), (550.0, 3.0, 0.3), (550.0, -1.0, 0.0), (0.0, 0.5, 0.0), (-300.0, 0.5, 0.0), (30000.0, 0.5, 0.0), (19.0, 20.0, 0.0), (20.0, 20.0, 2.5), (66.0, 20.0, 2.5), (67.0, 20.0, 2.4627), (100.0, 20.0, 1.65),
            (5000.0, 20.0, 0.033), (20000.0, 20.0, 0.00825), (20001.0, 20.0, 0.0), (60.0, 0.01, 0.0025), (60.0, 1.5, 0.375), (60.0, 9.0, 2.25), (60.0, 11.0, 2.5), (f64::NAN, 1.0, 0.0), (440.0, f64::INFINITY, 0.0), (f64::INFINITY, 1.0, 0.0)] {
            assert!((strength(f, v) - theirs).abs() < 5e-5, "tone({f}, {v}): {} not {theirs}", strength(f, v));
        }
    }
    #[test]
    fn what_is_heard() {
        let list = json!([{ "type": "expression", "id": "g", "latex": "g=440" }, { "type": "expression", "id": "a", "latex": "\\operatorname{tone}\\left(g\\right)" }, { "type": "expression", "id": "T", "latex": "T=\\operatorname{tone}\\left(\\left[200,300,1\\right],1\\right)" },
            { "type": "expression", "id": "h", "latex": "T", "hidden": true }, { "type": "expression", "id": "u", "latex": "\\left\\{g=1:T\\right\\}" }, { "type": "expression", "id": "f", "latex": "f\\left(x\\right)=\\operatorname{tone}\\left(x\\right)" }]);
        let mut g = Graph::load(&json!({ "graph": {}, "expressions": { "list": list } }), (1000.0, 600.0)).unwrap();
        assert_eq!(heard(&mut g), vec![(1, vec![[440.0, 0.125]]), (2, vec![[200.0, 0.25], [300.0, 0.25]]), (4, vec![])]);
    }
}
