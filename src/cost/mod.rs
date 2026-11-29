pub struct CostModel { pub name: String, pub input_per_mtok: f64, pub output_per_mtok: f64 }
pub struct CostAccumulator { pub input_tokens: u64, pub output_tokens: u64, pub model: CostModel }
impl CostAccumulator {
    pub fn new(model: CostModel) -> Self { Self { input_tokens: 0, output_tokens: 0, model } }
    pub fn add(&mut self, _input: u64, _output: u64) { todo!("Task 3") }
    pub fn total_cost(&self) -> f64 { todo!("Task 3") }
    pub fn total_tokens(&self) -> u64 { self.input_tokens + self.output_tokens }
}
pub fn get_pricing(_model_name: &str) -> CostModel { todo!("Task 3") }
pub fn estimate_tokens(_text: &str) -> u64 { todo!("Task 3") }
pub fn format_cost(_dollars: f64) -> String { todo!("Task 3") }
