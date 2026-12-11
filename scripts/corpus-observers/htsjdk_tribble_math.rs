mod probe {
    use translated::MathUtils_RunningStat as RunningStat;

    fn row(name: &str, stat: &RunningStat) {
        println!(
            "{name}|{}|{:x}|{:x}|{:x}",
            stat.num_data_values(),
            stat.mean().to_bits(),
            stat.variance().to_bits(),
            stat.standard_deviation().to_bits()
        );
    }

    pub fn run() {
        let mut stat = RunningStat::new();
        row("empty", &stat);
        stat.push(8.0);
        row("first", &stat);
        stat.push(10.0);
        row("second", &stat);
        stat.push(12.0);
        row("third", &stat);

        let mut independent = RunningStat::new();
        for sample in [-6.0, -2.0, 2.0] {
            independent.push(sample);
        }
        row("independent", &independent);
        stat.clear();
        row("cleared", &stat);
        stat.push(-4.0);
        row("reused", &stat);
        stat.push(4.0);
        row("reused-second", &stat);
        row("independent-retained", &independent);
    }
}

fn main() {
    probe::run();
}
