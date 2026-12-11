mod probe {
    use std::{cell::RefCell, rc::Rc};
    use translated::{
        Comparator, Histogram, Histogram_Bin as Bin, JavaBoxedInteger, JavaCheckedTreeCollection,
        JavaException, JavaString, java_reference_equals,
    };

    type Integer = JavaBoxedInteger;
    type IntegerHistogram = Histogram<Integer>;

    fn integer(value: i32) -> Option<Integer> {
        Some(Integer::value_of(value))
    }

    fn text(value: JavaString) -> String {
        String::from_utf16(value.units()).unwrap()
    }

    fn keys<K: 'static>(
        view: JavaCheckedTreeCollection<Option<K>>,
        item: impl Fn(K) -> String,
    ) -> String {
        let mut iterator = view.iterator();
        let mut rows = Vec::new();
        while iterator.has_next_result().unwrap() {
            let key = iterator.next_result().unwrap();
            rows.push(key.map(&item).unwrap_or_else(|| "null".into()));
        }
        format!("[{}]", rows.join(", "))
    }

    fn integer_keys(view: JavaCheckedTreeCollection<Option<Integer>>) -> String {
        keys(view, |key| key.primitive_value().to_string())
    }

    fn scalar(value: f64) -> String {
        if value.fract() == 0.0 {
            format!("{value:.1}")
        } else {
            value.to_string()
        }
    }

    fn query(label: &str, answer: Result<f64, JavaException>) {
        match answer {
            Ok(value) => {
                let bits = if value.is_nan() {
                    0x7ff8_0000_0000_0000
                } else {
                    value.to_bits()
                };
                println!("{label}={bits:x}");
            }
            Err(error) => {
                let class = error.class_name();
                let class = if class.contains('.') {
                    class.to_owned()
                } else {
                    format!("java.lang.{class}")
                };
                let message = error
                    .get_message()
                    .map(text)
                    .unwrap_or_else(|| "null".into());
                println!("{label}={class}|{message}");
            }
        }
    }

    pub fn run() {
        let histogram = Rc::new(RefCell::new(
            IntegerHistogram::new_java_lang_string_java_lang_string(
                JavaString::fresh("coordinate"),
                JavaString::fresh("n"),
            ),
        ));
        query(
            "emptyPercentile",
            IntegerHistogram::get_percentile_with_outer(histogram.clone(), 0.5),
        );
        IntegerHistogram::prefill_bins_with_outer(
            histogram.clone(),
            &[integer(1), integer(2), integer(3), integer(5)],
        )
        .unwrap();
        for (key, count) in [(1, 2.0), (2, 4.0), (3, 2.0), (5, 1.0)] {
            IntegerHistogram::increment_k_double_with_outer(histogram.clone(), integer(key), count)
                .unwrap();
        }
        let bin_label = IntegerHistogram::get_bin_label_with_outer(histogram.clone()).unwrap();
        let value_label = IntegerHistogram::get_value_label_with_outer(histogram.clone()).unwrap();
        println!("labels={}|{}", text(bin_label), text(value_label));
        let bin = IntegerHistogram::get_with_outer(histogram.clone(), integer(2))
            .unwrap()
            .unwrap();
        println!(
            "bins={}|{}",
            integer_keys(IntegerHistogram::key_set_with_outer(histogram.clone())),
            scalar(Bin::get_value_with_outer(bin.clone()))
        );
        query(
            "count",
            IntegerHistogram::get_count_with_outer(histogram.clone()),
        );
        query(
            "sum",
            IntegerHistogram::get_sum_with_outer(histogram.clone()),
        );
        query(
            "mean",
            IntegerHistogram::get_mean_with_outer(histogram.clone()),
        );
        query(
            "deviation",
            IntegerHistogram::get_standard_deviation_with_outer(histogram.clone()),
        );
        query(
            "median",
            IntegerHistogram::get_median_with_outer(histogram.clone()),
        );
        query(
            "percentile",
            IntegerHistogram::get_percentile_with_outer(histogram.clone(), 0.75),
        );
        query(
            "probability",
            IntegerHistogram::get_cumulative_probability_with_outer(histogram.clone(), 2.0),
        );
        query(
            "percentileZero",
            IntegerHistogram::get_percentile_with_outer(histogram.clone(), 0.0),
        );
        query(
            "percentileOne",
            IntegerHistogram::get_percentile_with_outer(histogram.clone(), 1.0),
        );

        let copy = Rc::new(RefCell::new(IntegerHistogram::new_histogram(
            histogram.clone(),
        )));
        let copy_bin = IntegerHistogram::get_with_outer(copy.clone(), integer(2))
            .unwrap()
            .unwrap();
        let equal = IntegerHistogram::equals_with_outer(
            copy.clone(),
            Some(Box::new(
                IntegerHistogram::__java_erased_reference_with_raw_fields(histogram.clone()),
            )),
        )
        .unwrap();
        println!("copy={}|{equal}", Rc::ptr_eq(&copy_bin, &bin));
        IntegerHistogram::increment_k_with_outer(copy.clone(), integer(2)).unwrap();
        IntegerHistogram::increment_k_with_outer(copy.clone(), integer(8)).unwrap();
        let retained = IntegerHistogram::get_with_outer(histogram.clone(), integer(2))
            .unwrap()
            .unwrap();
        let contains =
            IntegerHistogram::contains_key_with_outer(histogram.clone(), integer(8)).unwrap();
        println!(
            "mutation={}|{contains}",
            scalar(Bin::get_value_with_outer(retained))
        );
        IntegerHistogram::trim_by_width_with_outer(copy.clone(), 3).unwrap();
        println!(
            "width={}|{}",
            integer_keys(IntegerHistogram::key_set_with_outer(copy)),
            integer_keys(IntegerHistogram::key_set_with_outer(histogram.clone()))
        );
        IntegerHistogram::trim_by_tail_limit_with_outer(histogram.clone(), 2).unwrap();
        println!(
            "tail={}",
            integer_keys(IntegerHistogram::key_set_with_outer(histogram.clone()))
        );
        IntegerHistogram::increment_k_double_with_outer(histogram.clone(), integer(1), -3.0)
            .unwrap();
        query(
            "negative",
            IntegerHistogram::get_percentile_with_outer(histogram, 0.5),
        );

        let reverse = Comparator::<Option<JavaString>>::reverse_order();
        let words = Rc::new(RefCell::new(
            Histogram::<JavaString>::new_comparator(Some(reverse.clone())).unwrap(),
        ));
        Histogram::increment_k_double_with_outer(
            words.clone(),
            Some(JavaString::fresh("alpha")),
            1.0,
        )
        .unwrap();
        Histogram::increment_k_double_with_outer(
            words.clone(),
            Some(JavaString::fresh("beta")),
            2.0,
        )
        .unwrap();
        let comparator = Histogram::comparator_with_outer(words.clone());
        let word_bin = Histogram::get_with_outer(words.clone(), Some(JavaString::fresh("beta")))
            .unwrap()
            .unwrap();
        println!(
            "comparator={}|{}|{}",
            java_reference_equals(comparator.as_ref(), Some(&reverse)),
            keys(Histogram::key_set_with_outer(words.clone()), text),
            scalar(Bin::get_value_with_outer(word_bin))
        );
        query("nonnumeric", Histogram::get_mean_with_outer(words));
    }
}

fn main() {
    probe::run();
}
