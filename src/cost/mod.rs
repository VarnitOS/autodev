pub struct CostModel {
    pub name: String,
    pub input_per_mtok: f64,
    pub output_per_mtok: f64,
}

pub struct CostAccumulator {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub model: CostModel,
}

impl CostAccumulator {
    pub fn new(model: CostModel) -> Self {
        Self { input_tokens: 0, output_tokens: 0, model }
    }

    pub fn add(&mut self, input: u64, output: u64) {
        self.input_tokens += input;
        self.output_tokens += output;
    }

    pub fn total_cost(&self) -> f64 {
        (self.input_tokens as f64 / 1_000_000.0) * self.model.input_per_mtok
            + (self.output_tokens as f64 / 1_000_000.0) * self.model.output_per_mtok
    }

    pub fn total_tokens(&self) -> u64 {
        self.input_tokens + self.output_tokens
    }
}

static PRICING: &[(&str, f64, f64)] = &[
    ("sonnet-4.6",  3.0,  15.0),
    ("opus-4.7",   15.0,  75.0),
    ("haiku-4.5",   0.8,   4.0),
];

pub fn get_pricing(model_name: &str) -> CostModel {
    let (name, input, output) = PRICING
        .iter()
        .find(|(n, _, _)| *n == model_name)
        .copied()
        .unwrap_or_else(|| PRICING.iter().find(|(n, _, _)| *n == "sonnet-4.6").copied().unwrap());
    CostModel { name: name.to_string(), input_per_mtok: input, output_per_mtok: output }
}

pub fn estimate_tokens(text: &str) -> u64 {
    (text.len() as u64) / 4
}

pub fn format_cost(dollars: f64) -> String {
    format!("~${:.2}", dollars)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimate_tokens_chars_over_4() {
        assert_eq!(estimate_tokens("abcd"), 1);
        assert_eq!(estimate_tokens(&"a".repeat(400)), 100);
        assert_eq!(estimate_tokens(""), 0);
    }

    #[test]
    fn format_cost_tilde_two_decimals() {
        assert_eq!(format_cost(0.14), "~$0.14");
        assert_eq!(format_cost(0.0), "~$0.00");
        assert_eq!(format_cost(1.5), "~$1.50");
    }

    #[test]
    fn unknown_model_falls_back_to_sonnet() {
        let unknown = get_pricing("unknown-model-xyz");
        let sonnet = get_pricing("sonnet-4.6");
        assert_eq!(unknown.input_per_mtok, sonnet.input_per_mtok);
        assert_eq!(unknown.output_per_mtok, sonnet.output_per_mtok);
    }

    #[test]
    fn accumulator_total_cost_scales_by_pricing() {
        let model = get_pricing("sonnet-4.6");
        let rate = model.input_per_mtok;
        let mut acc = CostAccumulator::new(model);
        acc.add(1_000_000, 0);
        assert!((acc.total_cost() - rate).abs() < 0.001);
    }

    #[test]
    fn accumulator_total_tokens() {
        let mut acc = CostAccumulator::new(get_pricing("sonnet-4.6"));
        acc.add(100, 50);
        assert_eq!(acc.total_tokens(), 150);
    }
}
