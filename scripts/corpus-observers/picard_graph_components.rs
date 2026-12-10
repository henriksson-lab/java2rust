use translated::*;

mod observer {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    type Graph = Rc<RefCell<GraphUtils_Graph<JavaString>>>;
    type Nodes = Rc<RefCell<JavaNativeCollection<JavaString>>>;

    fn nodes_in_order(nodes: &Nodes) -> Vec<JavaString> {
        let mut iterator = java_native_collection_iterator_result(nodes).unwrap();
        let mut keys = Vec::new();
        while iterator.has_next_result().unwrap() {
            keys.push(iterator.next_result().unwrap());
        }
        keys
    }

    fn components(label: &str, graph: &Graph) {
        let map = GraphUtils_Graph::cluster_with_outer(graph.clone()).unwrap();
        let nodes = GraphUtils_Graph::get_nodes_with_outer(graph.clone());
        let components: Vec<_> = nodes_in_order(&nodes)
            .iter()
            .map(|node| map.get_result(node).unwrap().unwrap().primitive_value())
            .collect();
        println!("{label}={components:?}|{}", map.len());
    }

    fn add_node(graph: &Graph, node: JavaString) -> i32 {
        GraphUtils_Graph::add_node_with_outer(graph.clone(), node)
            .unwrap()
            .primitive_value()
    }

    fn add_edge(graph: &Graph, left: JavaString, right: JavaString) {
        GraphUtils_Graph::add_edge_with_outer(graph.clone(), left, right).unwrap();
    }

    pub fn run() {
        let graph = Rc::new(RefCell::new(GraphUtils_Graph::new()));
        let live_nodes = GraphUtils_Graph::get_nodes_with_outer(graph.clone());
        components("empty", &graph);
        let first = JavaString::fresh("first");
        let equal = JavaString::fresh("first");
        let first_index = add_node(&graph, first.clone());
        let equal_index = add_node(&graph, equal);
        let retained = live_nodes.borrow().list_get_result(0).unwrap();
        println!(
            "duplicate={first_index}|{equal_index}|{}",
            retained.identity_ptr() == first.identity_ptr()
        );

        let isolated = JavaString::intern_literal("isolated");
        let second = JavaString::intern_literal("second");
        let third = JavaString::intern_literal("third");
        let fourth = JavaString::intern_literal("fourth");
        add_node(&graph, isolated.clone());
        add_edge(&graph, first, second.clone());
        add_edge(&graph, third.clone(), fourth.clone());
        add_edge(&graph, second.clone(), third.clone());
        add_edge(&graph, second, third);
        add_edge(&graph, isolated.clone(), isolated.clone());
        let order: Vec<_> = nodes_in_order(&live_nodes)
            .iter()
            .map(|node| node.payload().scalar_string().unwrap())
            .collect();
        println!("order=[{}]", order.join(", "));
        components("joined", &graph);
        components("repeat", &graph);
        add_edge(&graph, fourth, isolated);
        components("all", &graph);
        let error = live_nodes
            .borrow_mut()
            .add_result(JavaString::fresh("invalid"))
            .unwrap_err();
        assert!(error.is_instance(&["java.lang.UnsupportedOperationException"]));
        println!("unmodifiable={}", live_nodes.borrow().len());
    }
}

fn main() {
    JavaNativeClassOriginProfile::Jdk19OrdinaryClasspath
        .install()
        .unwrap();
    java_class_initialization_register_current_thread_name("main".into());
    observer::run();
}
