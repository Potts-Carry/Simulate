//! Reproducible edit traces. The model tracks actual metadata tuples, including multiplicity.
use super::*;

struct Random(u64);
impl Random {
    fn pick(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 32) % n
    }
}

fn route(ids: &[u32]) -> String {
    let mut body = "FPN/RP".to_owned();
    for i in ids {
        body.push_str(&format!(":F:PT{i},N00000E{i:03}000"));
    }
    body
}

fn waypoint(i: u32, serial: u64) -> Value {
    json!({"ident":format!("PT{i}"),"lat":0,"lon":i,
        "name":format!("Visit {serial}"),"time":1800000000+serial,
        "turn":serial%3,"assigned":true,"altitude":1000+serial%300*100})
}

#[derive(Default)]
struct Plan {
    live: Vec<Value>,
    aside: Vec<Value>,
    gaps: Vec<usize>,
}

impl Plan {
    fn decide(
        &mut self,
        s: &mut FlightDeckSession,
        panel: &[u32],
        now: u64,
        expected: bool,
    ) -> Test {
        let reply = ask(
            s,
            now,
            &json!(self.live),
            json!({"history":self.aside,"gaps":self.gaps}),
        );
        let action = reply.take_field("action");
        let merge = action == "import" || action == "clear";
        assert_eq!(merge, expected, "at {now} {reply}");
        if !merge {
            return Ok(());
        }
        self.apply(&reply, panel, now)
    }

    fn apply(&mut self, reply: &Value, panel: &[u32], now: u64) -> Test {
        let before = self
            .live
            .iter()
            .chain(&self.aside)
            .cloned()
            .collect::<Vec<_>>();
        let sources: Vec<Option<usize>> = serde_json::from_value(reply.take_field("sources"))?;
        let panels: Vec<Option<usize>> = serde_json::from_value(reply.take_field("panels"))?;
        let aside: Vec<usize> = serde_json::from_value(reply.take_field("aside"))?;
        self.gaps = serde_json::from_value(reply.take_field("gaps"))?;
        assert_eq!(sources.len(), panels.len());
        assert_eq!(
            reply.take_field("localAltitude"),
            json!(sources.iter().map(Option::is_some).collect::<Vec<_>>())
        );
        assert_eq!(self.gaps.len(), aside.len());
        let mut used = sources
            .iter()
            .flatten()
            .chain(&aside)
            .copied()
            .collect::<Vec<_>>();
        used.sort_unstable();
        assert_eq!(
            used,
            (0..before.len()).collect::<Vec<_>>(),
            "lost or copied at {now}"
        );
        self.live.clear();
        for (slot, (source, p)) in sources.into_iter().zip(panels).enumerate() {
            let incoming = p.and_then(|i| panel.get(i)).copied();
            let point = if let Some(wp) = source.and_then(|i| before.get(i)) {
                if let Some(id) = incoming {
                    assert_eq!(wp.get("lon"), Some(&json!(id)));
                }
                wp.clone()
            } else {
                waypoint(
                    incoming.ok_or("missing panel point")?,
                    now * 100 + slot as u64,
                )
            };
            self.live.push(point);
        }
        self.aside = aside
            .iter()
            .filter_map(|i| before.get(*i).cloned())
            .collect();
        let mut after = self
            .live
            .iter()
            .chain(&self.aside)
            .cloned()
            .collect::<Vec<_>>();
        for wp in before {
            let position = after.iter().position(|p| p == &wp).ok_or("metadata lost")?;
            after.swap_remove(position);
        }
        Ok(())
    }
}

#[test]
fn ten_thousand_edit_sequences() -> Test {
    let mut rng = Random(0x6b7a_31fa_e67c_032d);
    let mut s = session()?;
    for t in 1..=6 {
        motion(&mut s, t * 1000, 7.);
    }
    for sequence in 0..10000_u64 {
        let start = 6001 + sequence * 32;
        let mut panel = vec![1, 2, 1];
        let mut plan = Plan::default();
        for (slot, id) in panel.iter().enumerate() {
            plan.live.push(waypoint(*id, start * 100 + slot as u64));
        }
        rx(&mut s, &route(&panel), start);
        assert_eq!(action(&mut s, start, json!({"manual":true})), "import");
        let mut pending = false;
        for step in 1..=16 {
            let t = start + step;
            motion(&mut s, t, 7.);
            let mut expect_merge = false;
            match rng.pick(9) {
                0..=2 => {
                    let next = (0..1 + rng.pick(6))
                        .map(|_| rng.pick(7) as u32)
                        .collect::<Vec<_>>();
                    expect_merge = panel != next;
                    panel = next;
                    rx(&mut s, &route(&panel), t);
                    if expect_merge {
                        pending = false;
                    }
                }
                3 => {
                    let slot = rng.pick(plan.live.len() as u64 + 1) as usize;
                    plan.live
                        .insert(slot, waypoint(rng.pick(7) as u32, t * 100));
                    if pending {
                        assert_eq!(action(&mut s, t, json!({"edited":true})), "kept");
                    }
                    pending = false;
                }
                4 => {
                    send(&mut s, t)?;
                    pending = true;
                }
                5 if !pending => {
                    expect_merge = !panel.is_empty();
                    panel.clear();
                    rx(&mut s, "FPN/RP", t);
                }
                6 => {
                    s.reset_connext();
                    rx(&mut s, &route(&panel), t);
                }
                7 => rx(&mut s, &route(&panel), t),
                _ => {
                    if let Some(wp) = plan.live.first_mut() {
                        let id = wp.get("lon").and_then(Value::as_u64).ok_or("bad point")?;
                        *wp = waypoint(id as u32, t * 100);
                        if pending {
                            assert_eq!(action(&mut s, t, json!({"edited":true})), "kept");
                        }
                        pending = false;
                    }
                }
            }
            plan.decide(&mut s, &panel, t, expect_merge)?;
        }
    }
    Ok(())
}
