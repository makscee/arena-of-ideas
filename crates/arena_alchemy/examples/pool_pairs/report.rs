use super::*;
use serde::Serializer;

// Ratio-of-sums with a start-clustered standard error. Keep one total per
// start, even for heroes that appeared on many boards of that run.
#[derive(Default)]
pub struct Margin {
    sums: BTreeMap<u32, (f64, usize)>,
    positive: usize,
    negative: usize,
    up10: usize,
    down10: usize,
}

impl Margin {
    pub fn add(&mut self, start: u32, pp: f64) {
        let s = self.sums.entry(start).or_default();
        s.0 += pp;
        s.1 += 1;
        self.positive += usize::from(pp > 1e-8);
        self.negative += usize::from(pp < -1e-8);
        self.up10 += usize::from(pp >= 10. - 1e-8);
        self.down10 += usize::from(pp <= -10. + 1e-8);
    }
}

impl Serialize for Margin {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let n = self.sums.values().map(|x| x.1).sum::<usize>();
        let m = self.sums.len();
        let mean = self.sums.values().map(|x| x.0).sum::<f64>() / n.max(1) as f64;
        let ci = (m > 1).then(|| {
            let ss: f64 = self
                .sums
                .values()
                .map(|&(s, k)| (s - mean * k as f64).powi(2))
                .sum();
            let d = 1.96 * (ss * m as f64 / (m - 1) as f64).sqrt() / n as f64;
            [mean - d, mean + d]
        });
        json!({"n":n, "starts":m, "mean_pp": (m > 0).then_some(mean), "ci95_pp":ci,
               "positive":self.positive, "negative":self.negative,
               "tied":n-self.positive-self.negative, "up10":self.up10, "down10":self.down10})
        .serialize(serializer)
    }
}

#[derive(Default, Serialize)]
pub struct HeroAudit {
    pub buy_minus_bank: Margin,
    pub buy_minus_skip: Margin,
    pub buy_minus_other_buy: Margin,
    pub buy_minus_stack: Margin,
    pub buy_minus_fuse: Margin,
    pub stack_minus_skip: Margin,
    pub muted: Margin,
    pub muted_leaf: Margin,
    pub peer: Margin,
}

#[derive(Default, Serialize)]
pub struct Audit {
    pub shops: shop::Shops,
    pub actions: BTreeMap<&'static str, shop::ActionAudit>,
    pub building: build::Building,
    pub heroes: BTreeMap<String, HeroAudit>,
    pub muted: BTreeMap<Ability, Margin>,
    pub muted_leaf: BTreeMap<Ability, Margin>,
    pub route_counters: BTreeMap<Ability, BTreeMap<&'static str, Margin>>,
    pub examples: BTreeMap<&'static str, Vec<Value>>,
}

#[derive(Serialize, Copy, Clone)]
pub struct At {
    pub start: u32,
    pub seed: u32,
    pub floor: usize,
    pub action_index: usize,
}

impl Audit {
    pub fn example(&mut self, kind: &'static str, at: At, info: impl FnOnce() -> Value) {
        let v = self.examples.entry(kind).or_default();
        if v.len() < 3 && !v.iter().any(|e| e["start"] == at.start) {
            let mut item = json!(at);
            item["detail"] = info();
            v.push(item);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeat_measurements_cluster_by_start() {
        let mut x = Margin::default();
        for _ in 0..4 {
            x.add(0, 10.);
        }
        assert_eq!(json!(x)["ci95_pp"], Value::Null);
        for _ in 0..4 {
            x.add(1, -10.);
        }
        let v = json!(x);
        assert_eq!(v["starts"], 2);
        assert_eq!(v["n"], 8);
        assert_eq!(v["up10"], 4);
        assert!((v["ci95_pp"][1].as_f64().unwrap() - 19.6).abs() < 1e-8);
    }
}
