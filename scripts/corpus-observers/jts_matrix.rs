mod probe {
    use std::{cell::RefCell, rc::Rc};
    use translated::{Matrix, java_register_local_array_class};

    type Row = Rc<RefCell<Vec<f64>>>;
    type Rows = Rc<RefCell<Vec<Option<Row>>>>;

    fn row(values: &[f64]) -> Row {
        java_register_local_array_class(Rc::new(RefCell::new(values.to_vec())), "[D")
    }

    fn rows(values: Vec<Option<Row>>) -> Rows {
        java_register_local_array_class(Rc::new(RefCell::new(values)), "[[D")
    }

    fn new_rows(values: &[&[f64]]) -> Rows {
        rows(values.iter().map(|value| Some(row(value))).collect())
    }

    fn row_text(value: &Row) -> String {
        format!("{:?}", &*value.borrow())
    }

    fn optional_text(value: Option<&Row>) -> String {
        value.map_or_else(|| "null".into(), row_text)
    }

    fn rows_text(value: &Rows) -> String {
        let text = value
            .borrow()
            .iter()
            .map(|value| optional_text(value.as_ref()))
            .collect::<Vec<_>>();
        format!("[{}]", text.join(", "))
    }

    fn solve(label: &str, a: &Rows, b: &Row) {
        match Matrix::solve(a.clone(), b.clone()) {
            Ok(solution) => println!(
                "{label}={}|{}|{}|{}",
                optional_text(solution.as_ref()),
                rows_text(a),
                row_text(b),
                solution
                    .as_ref()
                    .is_some_and(|result| Rc::ptr_eq(result, b))
            ),
            Err(error) => {
                let class = error.get_class().get_name();
                let message = error.message().scalar_string().unwrap().to_string();
                let detail = if class == "java.lang.IllegalArgumentException" {
                    message.as_str()
                } else {
                    "-"
                };
                println!("{label}={class}|{detail}");
            }
        }
    }

    fn cell_identity(a: &Rows, index: usize, target: &Row) -> bool {
        a.borrow()[index]
            .as_ref()
            .is_some_and(|value| Rc::ptr_eq(value, target))
    }

    fn failure_with_state(label: &str, a: &Rows, b: &Row) {
        let error = Matrix::solve(a.clone(), b.clone())
            .err()
            .expect("the original call must fail");
        println!(
            "{label}={}|{}|{}",
            error.get_class().get_name(),
            rows_text(a),
            row_text(b)
        );
    }

    pub fn run() {
        let _matrix = Matrix::new();
        solve("scalar", &new_rows(&[&[4.0]]), &row(&[10.0]));
        solve(
            "pivot",
            &new_rows(&[&[0.0, 2.0], &[4.0, 1.0]]),
            &row(&[6.0, 11.0]),
        );
        solve(
            "eliminate",
            &new_rows(&[&[2.0, 1.0, 0.0], &[2.0, 5.0, 2.0], &[0.0, 4.0, 3.0]]),
            &row(&[5.0, 15.0, 11.0]),
        );
        solve(
            "singular",
            &new_rows(&[&[1.0, 2.0], &[2.0, 4.0]]),
            &row(&[3.0, 6.0]),
        );
        solve("signed-zero-pivot", &new_rows(&[&[-0.0]]), &row(&[0.0]));
        solve("wrong-rows", &new_rows(&[&[1.0, 0.0]]), &row(&[1.0, 2.0]));
        solve(
            "wrong-columns",
            &new_rows(&[&[1.0], &[0.0, 1.0]]),
            &row(&[1.0, 2.0]),
        );
        solve("empty", &new_rows(&[]), &row(&[]));

        let alias = row(&[2.0, 1.0]);
        let aliases = rows(vec![Some(alias.clone()), Some(row(&[1.0, 2.0]))]);
        solve("right-side-row-alias", &aliases, &alias);
        println!(
            "row-alias={}|{}",
            cell_identity(&aliases, 0, &alias),
            row_text(&alias)
        );

        let retained = row(&[0.0, 2.0]);
        let pivot = rows(vec![Some(retained.clone()), Some(row(&[4.0, 1.0]))]);
        solve("retained-pivot-row", &pivot, &row(&[6.0, 11.0]));
        println!(
            "row-identity={}|{}",
            cell_identity(&pivot, 0, &retained),
            row_text(&retained)
        );

        let shared = row(&[2.0, 1.0]);
        let shared_rows = rows(vec![Some(shared.clone()), Some(shared.clone())]);
        let right = row(&[2.0, 3.0]);
        let solved = Matrix::solve(shared_rows.clone(), right.clone()).unwrap();
        let same_rows = {
            let values = shared_rows.borrow();
            Rc::ptr_eq(values[0].as_ref().unwrap(), values[1].as_ref().unwrap())
        };
        println!(
            "shared-rows={}|{same_rows}|{}|{}|{}",
            optional_text(solved.as_ref()),
            cell_identity(&shared_rows, 0, &shared),
            row_text(&shared),
            row_text(&right)
        );

        let ragged_left = row(&[0.0, 2.0]);
        let ragged_right = row(&[4.0]);
        let ragged = rows(vec![Some(ragged_left.clone()), Some(ragged_right.clone())]);
        failure_with_state("ragged-pivot", &ragged, &row(&[6.0, 11.0]));
        println!(
            "ragged-identity={}|{}",
            cell_identity(&ragged, 0, &ragged_left),
            cell_identity(&ragged, 1, &ragged_right)
        );

        let missing = rows(vec![Some(row(&[0.0, 2.0])), None]);
        failure_with_state("missing-row", &missing, &row(&[6.0, 11.0]));

        let fresh_matrix = new_rows(&[&[2.0]]);
        let fresh_right = row(&[4.0]);
        let first = Matrix::solve(fresh_matrix.clone(), fresh_right.clone())
            .unwrap()
            .unwrap();
        let second = Matrix::solve(fresh_matrix, fresh_right.clone())
            .unwrap()
            .unwrap();
        first.borrow_mut()[0] = 42.0;
        println!(
            "fresh-result={}|{}|{}|{}",
            !Rc::ptr_eq(&first, &second),
            !Rc::ptr_eq(&second, &fresh_right),
            row_text(&second),
            row_text(&fresh_right)
        );
    }
}

fn main() {
    probe::run();
}
